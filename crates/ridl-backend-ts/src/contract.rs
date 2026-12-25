//! This backend behind the backend contract (ADR-0020 decision 9): the
//! in-process face `ridlc` calls.
//!
//! **Transition.** The backend reads its doc comments from `request.model`,
//! and everything else from the raw IR: it is ported onto the model in steps,
//! after the Rust backend (`docs/design/codegen-plugins.md`). Until the port
//! is complete the backend value holds a [`RawIr`] as well. The codec file
//! reads the model only.

use ridl_ir::codegen::{self, RawIr, v1};
use ridl_ir::v2;

use crate::{GenerateError, OtherPackage, generate_codec_with, generate_named};

/// The option that asks for the codec file beside the module, as the
/// manifest's `[backend.typescript] codec = true` sets it, with the value
/// `true` or `false`.
pub const CODEC_OPTION: &str = "codec";

/// The TypeScript backend as a [`codegen::Backend`]: the file
/// `<artifact_base>.ts`, the module [`crate::generate`] emits with the doc
/// comments read from the request's model, and, when the option
/// `CODEC_OPTION` is `true` and the package gets a codec module, the file
/// `<artifact_base>.codec.ts` that [`crate::generate_codec_with`] emits. The
/// package gets one when it has a payload root that gets a codec, local or
/// foreign, a supported stream call, or a nested member whose interface
/// another package declares.
pub struct Backend<'a> {
    raw: RawIr<'a>,
}

impl<'a> Backend<'a> {
    /// A backend over the raw IR it still reads (module documentation).
    pub fn new(raw: RawIr<'a>) -> Self {
        Self { raw }
    }
}

impl Backend<'_> {
    /// Each package of the build, other than the one of this backend, that
    /// declares an interface which a nested member of `model` names, directly
    /// or through another such package, with its model lowered over the other
    /// packages of the build.
    fn lowered_nested_packages(&self, model: &v1::Model) -> Vec<(&v2::Package, v1::Model)> {
        let mut lowered: Vec<(&v2::Package, v1::Model)> = Vec::new();
        let mut wanted = nested_packages(model);
        while let Some(name) = wanted.pop() {
            if name == self.raw.package.name || lowered.iter().any(|(p, _)| p.name == name) {
                continue;
            }
            let Some(package) = self.raw.others.iter().find(|p| p.name == name) else {
                continue;
            };
            let scope: Vec<&v2::Package> = std::iter::once(self.raw.package)
                .chain(
                    self.raw
                        .others
                        .iter()
                        .copied()
                        .filter(|other| other.name != name),
                )
                .collect();
            let model = codegen::lower(package, &scope);
            wanted.extend(nested_packages(&model));
            lowered.push((package, model));
        }
        lowered
    }
}

/// The packages other than the one `model` describes that declare an
/// interface a nested member of `model` names.
fn nested_packages(model: &v1::Model) -> Vec<String> {
    let own = model
        .scope
        .as_ref()
        .map_or("", |scope| scope.package.as_str());
    model
        .interfaces
        .iter()
        .flat_map(|interface| &interface.slots)
        .filter_map(|slot| match &slot.occupant {
            Some(v1::interaction_slot::Occupant::Nested(nested)) => nested.target.as_ref(),
            _ => None,
        })
        .map(|target| target.package.clone())
        .filter(|package| package != own)
        .collect()
}

impl codegen::Backend for Backend<'_> {
    fn language(&self) -> &str {
        "typescript"
    }

    fn generate(&self, request: &v1::CodegenRequest) -> v1::CodegenResponse {
        let mut codec = false;
        for option in &request.options {
            if option.key != CODEC_OPTION {
                return refusal(format!(
                    "the typescript backend takes the option `{CODEC_OPTION}`; `{}` is not one \
                     it knows",
                    option.key
                ));
            }
            match option.value.as_str() {
                "true" => codec = true,
                "false" => codec = false,
                other => {
                    return refusal(format!(
                        "`{CODEC_OPTION}` is `{other}`; the value is `true` or `false`"
                    ));
                }
            }
        }
        let preamble = codegen::comment_preamble(&request.generated_marker, &request.header, "//");
        // A request built without a model is lowered here from the raw IR,
        // the same lowering `ridlc` performs for the request.
        let lowered;
        let model = match &request.model {
            Some(model) => model,
            None => {
                lowered = codegen::lower(self.raw.package, self.raw.others);
                &lowered
            }
        };
        let generated = match generate_named(self.raw.package, model, &request.artifact_base) {
            Ok(generated) => generated,
            Err(GenerateError::Unrepresentable(message)) => return refusal(message),
        };
        let mut files = vec![codegen::text_file(
            format!("{}.ts", request.artifact_base),
            format!("{preamble}/* eslint-disable */\n\n{}", generated.source),
        )];
        if codec {
            // The model of each package that declares an interface this
            // package nests, which the codec module reads its facts from.
            let lowered = self.lowered_nested_packages(model);
            let others: Vec<OtherPackage<'_>> = lowered
                .iter()
                .map(|(package, model)| OtherPackage { model, package })
                .collect();
            match generate_codec_with(model, self.raw.package, &others, &request.artifact_base) {
                Ok(Some(codec)) => files.push(codegen::text_file(
                    format!("{}.codec.ts", request.artifact_base),
                    format!("{preamble}/* eslint-disable */\n\n{}", codec.source),
                )),
                // A package with no payload root that gets a codec, no supported
                // stream call and no nested member of an interface of another
                // package has no codec file.
                Ok(None) => {}
                Err(GenerateError::Unrepresentable(message)) => return refusal(message),
            }
        }
        v1::CodegenResponse {
            files,
            diagnostics: Vec::new(),
        }
    }
}

fn refusal(message: String) -> v1::CodegenResponse {
    v1::CodegenResponse {
        files: Vec::new(),
        diagnostics: vec![codegen::error(message)],
    }
}
