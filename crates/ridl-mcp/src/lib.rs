//! The RIDL MCP server (ADR-0005 Layer B).
//!
//! Nine read-only workspace tools expose checks, declarations, references,
//! dependencies and compatibility comparisons over stdio behind `ridl mcp`.
//! The server consumes the shared compiler crates and their canonical IR JSON.

pub mod diff;
pub mod explain;
pub mod metrics;
pub mod query;
pub mod refs;
pub mod snapshot;
use ridl_core::diag::to_json;
use ridl_core::lint::apply_lint_levels;
pub mod types;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, Implementation, ServerCapabilities, ServerInfo};
use rmcp::schemars::JsonSchema;
use rmcp::service::QuitReason;
use rmcp::transport::stdio;
use rmcp::{ErrorData, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use serde::{Deserialize, Serialize};
use snapshot::{ToolError, lookup_snapshot, snapshot};
use types::{OverlayInput, WorkspaceStatus};

// This enum is the only gate on the profile, and its doc comment is the
// description the tool's JSON schema carries to an agent. `ridlc` reads the
// profile off the file extension and treats every extension that is not
// `.ridl` or `.rsdl` as typl, so a profile name this enum did not reject
// would be checked as typl rather than refused.
/// Which language a source text is parsed as. These are the three profiles the
/// compiler has; there is no rxdl or rmdl profile yet. An rsdl text
/// is checked as a workspace of one file, so the rsdl system checks run over
/// it as `ridl check` runs them over the same text in a file. The checks of
/// files beside a file on disk (an `interfaces.lock`, a `.ridl/baseline/`
/// snapshot) do not run: a source text has no such files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(crate = "rmcp::schemars")]
pub enum Profile {
    Typl,
    Ridl,
    Rsdl,
}

impl Profile {
    /// The path the source is registered under: `ridlc` selects the profile
    /// from the extension, and this path is what spans report.
    fn synthetic_path(self) -> &'static str {
        match self {
            Profile::Typl => "input.typl",
            Profile::Ridl => "input.ridl",
            Profile::Rsdl => "input.rsdl",
        }
    }
}

/// The `ridl_check` tool's input.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct CheckParams {
    /// The full text of one `.typl`, `.ridl` or `.rsdl` file.
    pub source: Option<String>,
    /// Which language `source` is parsed as.
    pub profile: Option<Profile>,
    /// The workspace root, a package directory or a source file, relative to the server's working directory unless absolute.
    pub path: Option<String>,
    /// Optional unsaved source files for path mode, refused in source mode.
    pub overlays: Option<Vec<OverlayInput>>,
}

/// The `ridl_check` tool's output.
#[derive(Debug, Serialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct CheckOutput {
    pub diagnostics: Vec<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<WorkspaceStatus>,
}

/// Checks `params.source` under `params.profile` against the embedded
/// `ridl.std`. Pure: no transport, no I/O.
fn check(params: &CheckParams) -> CheckOutput {
    let run = ridlc::check_source(
        params
            .profile
            .expect("source mode has a profile")
            .synthetic_path(),
        params.source.as_deref().expect("source mode has source"),
    );
    CheckOutput {
        diagnostics: to_json(&run.diagnostics, &run.sources)
            .iter()
            .map(|d| serde_json::to_value(d).expect("diagnostics serialize"))
            .collect(),
        workspace: None,
    }
}

/// The MCP server: the tool router and the version it advertises.
#[derive(Clone)]
pub struct RidlMcp {
    tool_router: ToolRouter<Self>,
    /// Reported as `serverInfo.version` in `get_info`. The `ridl` binary
    /// passes its own build version here (`with_version`), so `ridl mcp` and
    /// `ridl lsp` agree; a caller driving this library directly (including
    /// this crate's own tests) gets this crate's version through `new`.
    version: String,
    /// What source-mode `ridl_check` runs: [`check`], except in this crate's own tests.
    /// No input is known to make the compiler panic, so a test installs a
    /// function that does, to reach the handler's failure path.
    check: fn(&CheckParams) -> CheckOutput,
}

impl Default for RidlMcp {
    fn default() -> Self {
        Self::new()
    }
}

#[tool_router]
impl RidlMcp {
    /// A server reporting this crate's own version — the sensible default for
    /// anything that drives this library directly rather than through the
    /// `ridl` binary.
    pub fn new() -> Self {
        Self::with_version(env!("CARGO_PKG_VERSION"))
    }

    /// A server reporting `version` instead of the crate's own version.
    pub fn with_version(version: impl Into<String>) -> Self {
        Self {
            tool_router: Self::tool_router(),
            version: version.into(),
            check,
        }
    }

    #[tool(output_schema = rmcp::handler::server::common::schema_for_output::<explain::ExplainOutput>(), description = "Explain a diagnostic code or diff category word.")]
    async fn ridl_explain(
        &self,
        Parameters(input): Parameters<explain::ExplainInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let output = tokio::task::spawn_blocking(move || explain::explain(&input))
            .await
            .map_err(checker_failed)?;
        match output {
            Ok(output) => {
                let value = serde_json::to_value(&output)
                    .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
                Ok(CallToolResult::structured(value))
            }
            Err(error) => Ok(error.into_result()),
        }
    }
    #[tool(output_schema = rmcp::handler::server::common::schema_for_output::<serde_json::Map<String, serde_json::Value>>(), description = "Compare source workspaces or IR snapshots. Overlays apply only to the new source side. Read-only and offline.")]
    async fn ridl_diff(
        &self,
        Parameters(input): Parameters<diff::DiffInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let output = tokio::task::spawn_blocking(move || diff::diff(&input))
            .await
            .map_err(checker_failed)?;
        match output {
            Ok(output) => {
                let value = serde_json::to_value(&output)
                    .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
                Ok(CallToolResult::structured(value))
            }
            Err(error) => Ok(error.into_result()),
        }
    }
    #[tool(output_schema = rmcp::handler::server::common::schema_for_output::<refs::ReferencesOutput>(), description = "List declarations and interactions using a declaration. Pass the workspace root as `path`; overlays apply unsaved text. Read-only and offline.")]
    async fn ridl_references(
        &self,
        Parameters(input): Parameters<query::NameInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let output = tokio::task::spawn_blocking(move || {
            let snap = lookup_snapshot(&input.path, input.overlays.as_deref().unwrap_or_default())?;
            refs::references(&snap, &input)
        })
        .await
        .map_err(checker_failed)?;
        match output {
            Ok(output) => {
                let value = serde_json::to_value(&output)
                    .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
                Ok(CallToolResult::structured(value))
            }
            Err(error) => Ok(error.into_result()),
        }
    }
    #[tool(output_schema = rmcp::handler::server::common::schema_for_output::<refs::DependenciesOutput>(), description = "List package imports, dependencies and dependents. Pass the workspace root as `path`; overlays apply unsaved text. Read-only and offline.")]
    async fn ridl_dependencies(
        &self,
        Parameters(input): Parameters<refs::DependenciesInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let output = tokio::task::spawn_blocking(move || {
            let snap = lookup_snapshot(&input.path, input.overlays.as_deref().unwrap_or_default())?;
            refs::dependencies(&snap, &input)
        })
        .await
        .map_err(checker_failed)?;
        match output {
            Ok(output) => {
                let value = serde_json::to_value(&output)
                    .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
                Ok(CallToolResult::structured(value))
            }
            Err(error) => Ok(error.into_result()),
        }
    }
    #[tool(output_schema = rmcp::handler::server::common::schema_for_output::<metrics::MetricsOutput>(), description = "Report workspace package fan-in, fan-out, instability and interface cohesion groups. Pass the workspace root as `path`. Read-only and offline.")]
    async fn ridl_metrics(
        &self,
        Parameters(input): Parameters<metrics::MetricsInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let output = tokio::task::spawn_blocking(move || {
            let snap = snapshot(&input.path, &[])?;
            snap.require_compatible_release()?;
            metrics::metrics(&snap, &input)
        })
        .await
        .map_err(checker_failed)?;
        match output {
            Ok(output) => {
                let value = serde_json::to_value(&output)
                    .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
                Ok(CallToolResult::structured(value))
            }
            Err(error) => Ok(error.into_result()),
        }
    }
    #[tool(output_schema = rmcp::handler::server::common::schema_for_output::<query::ResolveOutput>(), description = "Resolve a declaration by name. Pass the workspace root as `path`; overlays apply unsaved text. Read-only and offline.")]
    async fn ridl_resolve(
        &self,
        Parameters(input): Parameters<query::NameInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let output = tokio::task::spawn_blocking(move || {
            let snap = lookup_snapshot(&input.path, input.overlays.as_deref().unwrap_or_default())?;
            query::resolve(&snap, &input)
        })
        .await
        .map_err(checker_failed)?;
        match output {
            Ok(output) => {
                let value = serde_json::to_value(&output)
                    .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
                Ok(CallToolResult::structured(value))
            }
            Err(error) => Ok(error.into_result()),
        }
    }
    #[tool(output_schema = rmcp::handler::server::common::schema_for_output::<query::DescribeOutput>(), description = "Describe a declaration that is not an interface or a service in canonical IR JSON. Pass the workspace root as `path`; overlays apply unsaved text. Read-only and offline.")]
    async fn ridl_describe_type(
        &self,
        Parameters(input): Parameters<query::NameInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let output = tokio::task::spawn_blocking(move || {
            let snap = lookup_snapshot(&input.path, input.overlays.as_deref().unwrap_or_default())?;
            query::describe_type(&snap, &input)
        })
        .await
        .map_err(checker_failed)?;
        match output {
            Ok(output) => {
                let value = serde_json::to_value(&output)
                    .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
                Ok(CallToolResult::structured(value))
            }
            Err(error) => Ok(error.into_result()),
        }
    }
    #[tool(output_schema = rmcp::handler::server::common::schema_for_output::<query::InteractionsOutput>(), description = "List an interface, or the inline shape of a service, and its interactions in source order. Pass the workspace root as `path`; overlays apply unsaved text. Read-only and offline.")]
    async fn ridl_list_interactions(
        &self,
        Parameters(input): Parameters<query::InterfaceInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let input: query::NameInput = input.into();
        let output = tokio::task::spawn_blocking(move || {
            let snap = lookup_snapshot(&input.path, input.overlays.as_deref().unwrap_or_default())?;
            query::list_interactions(&snap, &input)
        })
        .await
        .map_err(checker_failed)?;
        match output {
            Ok(output) => {
                let value = serde_json::to_value(&output)
                    .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
                Ok(CallToolResult::structured(value))
            }
            Err(error) => Ok(error.into_result()),
        }
    }
    #[tool(
        name = "ridl_check",
        output_schema = rmcp::handler::server::common::schema_for_output::<CheckOutput>(),
        description = "Pass the workspace root as `path` to check its files, with optional unsaved-text overlays. Read-only and offline. Alternatively, type-check one typl, ridl or rsdl source text against the embedded ridl.std. Returns the compiler's coded diagnostics with their spans and fix-its; a lint diagnostic also names its lint. In source mode every lint has its default level, and a `// lint: allow` directive in the text also applies. In source mode every span reports the path `input.typl`, `input.ridl` or `input.rsdl`, a fixed synthetic name for the text you supplied rather than a file on disk. In source mode the text is checked as a workspace of one file, so the workspace-wide checks run over it as `ridl check` runs them, the rsdl system checks included. Source mode does not check files beside the input, such as `interfaces.lock` and `.ridl/baseline/`. Path mode checks `interfaces.lock` and reports real source paths. Path mode applies the workspace's `[lints]` levels, so a lint's severity follows ridl.toml and a lint at `allow`, or allowed by a `// lint: allow` directive, is not reported. It omits remote fetching, the `ridl.lock` round trip and baseline checks."
    )]
    async fn ridl_check(
        &self,
        Parameters(params): Parameters<CheckParams>,
    ) -> Result<CallToolResult, ErrorData> {
        // The check is synchronous compiler work, so it runs on the blocking
        // pool rather than on the worker that drives the transport. That is
        // also what turns a panic in the compiler into an error this call
        // reports: `rmcp` spawns one task per request and sends the response
        // from it, so a panic that unwound through this handler would end
        // that task before any response was sent, leave the client waiting
        // until its own timeout, and leave the request's cancellation token
        // in the SDK's pool. Tokio catches the blocking task's panic instead
        // and hands it back here as a `JoinError`.
        let check = self.check;
        let output = tokio::task::spawn_blocking(move || {
            const MESSAGE: &str =
                "pass either `source` with `profile`, or `path` with optional `overlays`";
            match (&params.source, &params.path, params.profile) {
                (Some(_), None, Some(_)) if params.overlays.is_none() => Ok(check(&params)),
                (None, Some(path), None) => {
                    let mut snap = snapshot(path, params.overlays.as_deref().unwrap_or_default())?;
                    // `ridl_check` reports to an agent, so it applies the
                    // project's `[lints]` levels here, before the JSON and the
                    // status counts are built (ADR-0024 decision 8).
                    // `snapshot` itself does not apply them: the lookup tools
                    // share it and keep the emitted severities. The directives
                    // are reported first, once, over the whole workspace
                    // (decision 19).
                    snap.report_directives();
                    apply_lint_levels(
                        &mut snap.output.diagnostics,
                        &snap.output.sources,
                        &snap.output.lints,
                    );
                    Ok(CheckOutput {
                        diagnostics: to_json(&snap.output.diagnostics, &snap.output.sources)
                            .iter()
                            .map(|d| serde_json::to_value(d).expect("diagnostics serialize"))
                            .collect(),
                        workspace: Some(snap.status()),
                    })
                }
                _ => Err(ToolError::Request(MESSAGE.into())),
            }
        })
        .await
        .map_err(checker_failed)?;
        match output {
            Ok(output) => {
                let value = serde_json::to_value(&output)
                    .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
                Ok(CallToolResult::structured(value))
            }
            Err(error) => Ok(error.into_result()),
        }
    }
}

/// The error a `tools/call` gets when the blocking task running the check
/// did not return: the compiler panicked, or the runtime shut down under
/// it. The message says the checker failed and carries the panic's own
/// message when it has one — the backtrace, when there is one, stays on
/// stderr where the panic hook wrote it, never in the response.
fn checker_failed(err: tokio::task::JoinError) -> ErrorData {
    let mut message = String::from("the checker failed on this input");
    if err.is_panic() {
        let payload = err.into_panic();
        let text = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str));
        if let Some(text) = text {
            message.push_str(": ");
            message.push_str(text);
        }
    }
    ErrorData::internal_error(message, None)
}

// `router = self.tool_router` rather than the macro's default
// `Self::tool_router()`, which would rebuild the router on every request.
#[tool_handler(router = self.tool_router)]
impl ServerHandler for RidlMcp {
    fn get_info(&self) -> ServerInfo {
        ServerInfo::new(ServerCapabilities::builder().enable_tools().build())
            // Without this, `ServerInfo::new` keeps
            // `Implementation::from_build_env()`, whose `env!` calls expand
            // inside rmcp: every host would display and log this server as
            // `rmcp` at the SDK's version, not this crate's own version or
            // (through `with_version`) the `ridl` binary's build version.
            .with_server_info(Implementation::new("ridl-mcp", self.version.clone()))
            .with_instructions(
                "ridl_check: check workspace files or one source text.\n\
                 ridl_explain: explain a diagnostic code or diff category.\n\
                 ridl_resolve: resolve a declaration and its location.\n\
                 ridl_describe_type: describe a declaration that is not an interface or a service.\n\
                 ridl_list_interactions: list an interface's or an inline service's interactions.\n\
                 ridl_references: list declarations and interactions using a declaration.\n\
                 ridl_dependencies: list package dependencies and dependents.\n\
                 ridl_metrics: report package coupling and interface cohesion.\n\
                 ridl_diff: compare source workspaces or IR snapshots.\n\
                 Pass the workspace root (the directory that holds its ridl.toml) as `path`. Tools are read-only: they never write files and never fetch remote imports. Use `overlays` to check unsaved text.",
            )
    }
}

/// Serves the MCP protocol over this process's stdin and stdout until the
/// client disconnects, reporting `version` instead of this crate's own
/// version when one is given — the `ridl` binary passes its build version
/// here, so `ridl mcp` and `ridl lsp` agree. `None` is this crate's own
/// version, `RidlMcp::new`'s default; the `ridl` binary is this function's
/// only caller today, and it always passes `Some`.
pub async fn serve_stdio_with_version(
    version: Option<&str>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let server = match version {
        Some(version) => RidlMcp::with_version(version),
        None => RidlMcp::new(),
    };
    let service = server.serve(stdio()).await?;
    // No test reaches the error of `waiting()`. It is a `JoinError` of the
    // serve loop task itself, which no input over the transport can cause, and
    // the function binds this process's own stdin and stdout, so a test cannot
    // replace the transport either. `outcome` is tested on its own.
    let reason = service.waiting().await?;
    outcome(reason)
}

/// Maps the reason the serve loop ended onto what `ridl mcp` reports
/// (ADR-0010 decision 1, the `ridl mcp` row): `Ok` is exit 0, `Err` exit 2.
///
/// - `Closed`: the transport's input ended. That is the host closing this
///   process's stdin, which is how a stdio host ends an MCP session: a clean
///   end. `rmcp` reports a read failure on stdin the same way, after logging
///   it, so that case is not distinguishable here.
/// - `Cancelled`: the owner of the running service cancelled it. Nothing in
///   this crate does, so the variant is not reached today; it is a deliberate
///   stop, not a failure.
/// - `JoinError`: a task the SDK spawned to send a server-initiated request to
///   the client panicked or was cancelled. The SDK's own comment on it reads
///   "serious, we should quit": a failure.
/// - Any variant a later `rmcp` release adds is a failure until it is
///   classified here: the enum is `#[non_exhaustive]`, and an unclassified
///   reason must not pass as a clean end.
fn outcome(reason: QuitReason) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    match reason {
        QuitReason::Closed | QuitReason::Cancelled => Ok(()),
        QuitReason::JoinError(err) => Err(format!("the MCP session task failed: {err}").into()),
        other => Err(format!("the MCP session ended for an unclassified reason: {other:?}").into()),
    }
}

#[cfg(test)]
mod tests {
    use rmcp::model::ContentBlock;
    use std::time::Duration;

    use serde_json::json;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, ReadHalf, WriteHalf};

    use super::*;

    #[test]
    fn instructions_name_every_tool_and_the_read_only_workspace_contract() {
        let server = RidlMcp::new();
        let instructions = server.get_info().instructions.unwrap();
        for tool in server.tool_router.list_all() {
            assert!(
                instructions
                    .lines()
                    .any(|line| line.starts_with(tool.name.as_ref())),
                "{} is absent from instructions",
                tool.name
            );
        }
        assert!(instructions.contains("Pass the workspace root (the directory that holds its ridl.toml) as `path`. Tools are read-only: they never write files and never fetch remote imports. Use `overlays` to check unsaved text."));
    }

    #[test]
    fn the_tool_list_is_pinned() {
        let mut tools = RidlMcp::new().tool_router.list_all();
        tools.sort_by(|a, b| a.name.cmp(&b.name));
        let names = tools.iter().map(|t| t.name.as_ref()).collect::<Vec<_>>();
        assert_eq!(
            names,
            [
                "ridl_check",
                "ridl_dependencies",
                "ridl_describe_type",
                "ridl_diff",
                "ridl_explain",
                "ridl_list_interactions",
                "ridl_metrics",
                "ridl_references",
                "ridl_resolve"
            ]
        );
        let actual = serde_json::to_value(tools).unwrap();
        let expected: serde_json::Value =
            serde_json::from_str(include_str!("../tests/tools.json")).unwrap();
        assert!(
            actual == expected,
            "{}\nthe MCP tool surface is an external contract (ADR-0005 §7, as amended by the 1a design); if this change only adds, replace tests/tools.json with the JSON above",
            serde_json::to_string_pretty(&actual).unwrap()
        );
    }

    #[tokio::test]
    async fn release_refusal_is_reported_by_every_workspace_tool() {
        let running = ridlc::running_release();
        let pin = format!("{}.{}.0", running.major, running.minor + 1);
        let copy = snapshot::tests::TempWorkspace::copy("ws");
        let manifest = copy.0.join("ridl.toml");
        let text = std::fs::read_to_string(&manifest).unwrap();
        std::fs::write(
            &manifest,
            text.replace(
                "[workspace]",
                &format!("[workspace]\nridl-version = \"{pin}\""),
            ),
        )
        .unwrap();
        let server = RidlMcp::new();
        for path in [copy.0.clone(), copy.0.join("b")] {
            let path = path.to_str().unwrap();
            let check = server
                .ridl_check(Parameters(
                    serde_json::from_value(json!({"path":path})).unwrap(),
                ))
                .await
                .unwrap();
            let data = check.structured_content.unwrap();
            assert_eq!(data["diagnostics"].as_array().unwrap().len(), 1);
            assert_eq!(data["diagnostics"][0]["code"], "MANI-026");
            assert_eq!(
                data["diagnostics"][0]["span"]["path"],
                manifest.to_str().unwrap()
            );
            let results = [
                server
                    .ridl_metrics(Parameters(
                        serde_json::from_value(json!({"path":path})).unwrap(),
                    ))
                    .await
                    .unwrap(),
                server
                    .ridl_resolve(Parameters(
                        serde_json::from_value(json!({"path":path,"name":"Speed"})).unwrap(),
                    ))
                    .await
                    .unwrap(),
                server
                    .ridl_describe_type(Parameters(
                        serde_json::from_value(json!({"path":path,"name":"Speed"})).unwrap(),
                    ))
                    .await
                    .unwrap(),
                server
                    .ridl_list_interactions(Parameters(
                        serde_json::from_value(json!({"path":path,"interface":"Sensor"})).unwrap(),
                    ))
                    .await
                    .unwrap(),
                server
                    .ridl_references(Parameters(
                        serde_json::from_value(json!({"path":path,"name":"Speed"})).unwrap(),
                    ))
                    .await
                    .unwrap(),
                server
                    .ridl_dependencies(Parameters(
                        serde_json::from_value(json!({"path":path})).unwrap(),
                    ))
                    .await
                    .unwrap(),
                server
                    .ridl_diff(Parameters(
                        serde_json::from_value(json!({"old":path,"new":path})).unwrap(),
                    ))
                    .await
                    .unwrap(),
            ];
            for result in results {
                assert_eq!(result.is_error, Some(true), "{result:?}");
                let serialized = serde_json::to_string(&result).unwrap();
                assert!(serialized.contains("MANI-026"), "{serialized}");
                assert!(
                    serialized.contains(&format!("ridl toolchain install {pin}")),
                    "{serialized}"
                );
            }
        }
        let explained = server
            .ridl_explain(Parameters(
                serde_json::from_value(json!({"code":"MANI-026"})).unwrap(),
            ))
            .await
            .unwrap();
        assert_ne!(explained.is_error, Some(true));
        let checked = server
            .ridl_check(Parameters(
                serde_json::from_value(
                    json!({"source":"package demo\ntype Value: integer\n","profile":"typl"}),
                )
                .unwrap(),
            ))
            .await
            .unwrap();
        assert_ne!(checked.is_error, Some(true));
        assert!(
            !serde_json::to_string(&checked)
                .unwrap()
                .contains("MANI-026")
        );
    }

    #[tokio::test]
    async fn release_refusal_from_root_overlay_precedes_source_validation() {
        let running = ridlc::running_release();
        let pin = format!("{}.{}.0", running.major, running.minor + 1);
        let copy = snapshot::tests::TempWorkspace::copy("ws");
        let manifest = copy.0.join("ridl.toml");
        let disk = std::fs::read_to_string(&manifest).unwrap();
        let params = json!({
            "path": copy.0.join("b"),
            "overlays": [
                {"path": manifest, "source": disk.replace("[workspace]", &format!("[workspace]\nridl-version = \"{pin}\""))},
                {"path": copy.0.join("invalid.txt"), "source": "not a language source"}
            ]
        });
        let server = RidlMcp::new();
        let result = server
            .ridl_check(Parameters(serde_json::from_value(params.clone()).unwrap()))
            .await
            .unwrap();
        assert_ne!(
            result.is_error,
            Some(true),
            "root refusal is a diagnostic result: {result:?}"
        );
        let data = result.structured_content.unwrap();
        assert_eq!(data["diagnostics"].as_array().map(Vec::len), Some(1));
        assert_eq!(data["diagnostics"][0]["code"], "MANI-026");
        assert_eq!(
            data["diagnostics"][0]["span"]["path"],
            manifest.to_str().unwrap()
        );
        let mut lookup = params;
        lookup["name"] = json!("Speed");
        let result = server
            .ridl_resolve(Parameters(serde_json::from_value(lookup).unwrap()))
            .await
            .unwrap();
        assert_eq!(result.is_error, Some(true));
        assert!(serde_json::to_string(&result).unwrap().contains("MANI-026"));
        assert_eq!(std::fs::read_to_string(manifest).unwrap(), disk);
    }

    #[tokio::test]
    async fn path_mode_check_matches_to_json() {
        let path = snapshot::tests::fixture("ws-diag");
        let output = ridlc::compile_workspace(
            &mut ridl_core::RidlDatabase::default(),
            std::path::Path::new(&path),
        )
        .unwrap();
        let expected = serde_json::to_value(to_json(&output.diagnostics, &output.sources)).unwrap();
        let params = serde_json::from_value(json!({"path": path})).unwrap();
        let result = RidlMcp::new().ridl_check(Parameters(params)).await.unwrap();
        let value = result.structured_content.unwrap();
        assert_eq!(value["diagnostics"], expected);
        let all_diagnostics = value["diagnostics"].as_array().unwrap();
        let missing_docs_code = ridl_core::lint::lint_by_name("missing-docs")
            .unwrap()
            .code
            .as_str();
        let expected_codes = std::iter::once("TYPL-103")
            .chain(std::iter::repeat_n(missing_docs_code, 15))
            .chain(std::iter::once("TYPL-011"))
            .chain(std::iter::repeat_n(missing_docs_code, 8))
            .collect::<Vec<_>>();
        assert_eq!(
            all_diagnostics
                .iter()
                .map(|diagnostic| diagnostic["code"].as_str().unwrap())
                .collect::<Vec<_>>(),
            expected_codes
        );
        assert!(
            all_diagnostics
                .iter()
                .filter(|diagnostic| diagnostic["lint"] == "missing-docs")
                .all(|diagnostic| diagnostic["severity"] == "warning")
        );
        // Keep the incoming fixture allowance while checking every other diagnostic exactly.
        let exact_diagnostics = all_diagnostics
            .iter()
            .filter(|diagnostic| diagnostic["lint"] != "missing-docs")
            .collect::<Vec<_>>();
        assert_eq!(
            exact_diagnostics
                .iter()
                .map(|d| d["code"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["TYPL-103", "TYPL-011"]
        );
        assert_eq!(
            serde_json::to_value(exact_diagnostics).unwrap(),
            serde_json::json!([
                {
                    "code": "TYPL-103",
                    "severity": "warning",
                    "lint": "unbounded-length",
                    "message": "`string` without explicit bounds; the default `[0..256]` applies",
                    "span": {
                        "path": format!("{}/a/a.ridl", path),
                        "start": {
                            "line": 25,
                            "column": 11
                        },
                        "end": {
                            "line": 25,
                            "column": 17
                        }
                    },
                    "labels": [],
                    "fixes": []
                },
                {
                    "code": "TYPL-011",
                    "severity": "error",
                    "message": "unknown type name `Missing`",
                    "span": {
                        "path": format!("{}/b/b.ridl", path),
                        "start": {
                            "line": 18,
                            "column": 25
                        },
                        "end": {
                            "line": 18,
                            "column": 32
                        }
                    },
                    "labels": [],
                    "fixes": []
                }
            ])
        );
    }

    // TYPL-410 (`doc-comment-style`) is `allow` by default (ADR-0026 decision
    // 8). A lookup tool applies no lint levels, so it leaves the lint out of
    // `workspace.warnings`; `ridl_check` applies the levels and reports the
    // lint once the project sets it to `warn`.
    #[tokio::test]
    async fn an_allow_by_default_lint_is_counted_only_where_a_project_sets_it() {
        let copy = snapshot::tests::TempWorkspace::copy("ws");
        let path = copy.0.to_str().unwrap().to_string();
        let b = copy.0.join("b/b.ridl");
        let resolve = |path: String| async move {
            let input =
                serde_json::from_value(json!({"path": path, "name": "fx.b.Level"})).unwrap();
            let result = RidlMcp::new()
                .ridl_resolve(Parameters(input))
                .await
                .unwrap();
            result.structured_content.unwrap()["workspace"]["warnings"].clone()
        };
        let with_line_doc = resolve(path.clone()).await;
        let text = std::fs::read_to_string(&b).unwrap();
        let line_doc = "/// A window size, local to this package.";
        assert!(text.contains(line_doc));
        std::fs::write(
            &b,
            text.replace(line_doc, "/** A window size, local to this package. */"),
        )
        .unwrap();
        assert_eq!(resolve(path.clone()).await, with_line_doc);

        let check = |path: String| async move {
            let params = serde_json::from_value(json!({"path": path})).unwrap();
            let result = RidlMcp::new().ridl_check(Parameters(params)).await.unwrap();
            let value = result.structured_content.unwrap();
            value["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|d| d["code"] == "TYPL-410")
                .map(|d| d["severity"].as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        };
        assert!(check(path.clone()).await.is_empty());
        let manifest = copy.0.join("ridl.toml");
        let mut root = std::fs::read_to_string(&manifest).unwrap();
        root.push_str("\n[lints]\ndoc-comment-style = \"warn\"\n");
        std::fs::write(&manifest, root).unwrap();
        assert_eq!(check(path.clone()).await, ["warning"]);
        assert_eq!(resolve(path).await, with_line_doc);
    }

    // A `.rxdl` overlay in a package directory is accepted (ADR-0025 decision
    // 7): the loader reports it as the warning RIDL-417 on the overlay's path
    // and does not compile it, so the check is not a tool error and the
    // overlay's text draws no diagnostic. The text names an unknown type, which would draw TYPL-011
    // if the overlay were compiled.
    #[tokio::test]
    async fn path_mode_check_reports_a_rxdl_overlay_as_ridl_417() {
        let path = snapshot::tests::fixture("ws");
        let overlay = format!("{path}/a/new.rxdl");
        let params = serde_json::from_value(json!({
            "path": path,
            "overlays": [{"path": overlay, "source": "package fx.a\ntype Bad: Missing\n"}]
        }))
        .unwrap();
        let result = RidlMcp::new().ridl_check(Parameters(params)).await.unwrap();
        assert_ne!(result.is_error, Some(true), "{:?}", result.content);
        let value = result.structured_content.unwrap();
        let ridl_417 = value["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| d["code"] == "RIDL-417")
            .collect::<Vec<_>>();
        assert_eq!(ridl_417.len(), 1, "{value:?}");
        assert_eq!(ridl_417[0]["severity"], "warning");
        assert_eq!(ridl_417[0]["lint"], "unsupported-source-file");
        assert_eq!(ridl_417[0]["span"]["path"], overlay);
        assert_eq!(value["workspace"]["errors"], 0);
        assert!(
            value["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .all(|d| d["code"] != "TYPL-011"),
            "{value:?}"
        );
        // The warning is counted: one more than the same check without the overlay.
        let without = RidlMcp::new()
            .ridl_check(Parameters(
                serde_json::from_value(json!({"path": path})).unwrap(),
            ))
            .await
            .unwrap()
            .structured_content
            .unwrap();
        assert_eq!(
            value["workspace"]["warnings"].as_u64().unwrap(),
            without["workspace"]["warnings"].as_u64().unwrap() + 1
        );
    }

    // An overlay with any other extension is still a tool error (ADR-0025
    // decision 7): only `.typl`, `.ridl`, `.rsdl`, `.rxdl` and `.rmdl` are
    // accepted.
    #[tokio::test]
    async fn path_mode_check_refuses_a_txt_overlay() {
        let path = snapshot::tests::fixture("ws");
        let overlay = format!("{path}/a/notes.txt");
        let params = serde_json::from_value(json!({
            "path": path,
            "overlays": [{"path": overlay, "source": "package fx.a\n"}]
        }))
        .unwrap();
        let result = RidlMcp::new().ridl_check(Parameters(params)).await.unwrap();
        assert_eq!(result.is_error, Some(true));
        let [ContentBlock::Text(text)] = result.content.as_slice() else {
            panic!("one text block");
        };
        assert!(text.text.contains("notes.txt"), "{}", text.text);
        assert!(
            text.text
                .ends_with("is not a `.typl`, `.ridl`, `.rsdl`, `.rxdl` or `.rmdl` file"),
            "{}",
            text.text
        );
    }

    // A lone `.rxdl` or `.rmdl` file as the path, with or without an overlay
    // of the same path, is a tool error that names the extension (ADR-0025
    // decision 7 as amended): the loader refuses the entry in single-file mode.
    #[tokio::test]
    async fn path_mode_check_refuses_a_lone_rxdl_or_rmdl_file() {
        for extension in ["rxdl", "rmdl"] {
            let dir = std::env::temp_dir()
                .join(format!("ridl-mcp-lone-{extension}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let file = dir.join(format!("hmi.{extension}"));
            std::fs::write(&file, "package veh.hmi\n").unwrap();
            let path = file.to_str().unwrap().to_string();
            for overlays in [
                json!([]),
                json!([{"path": path, "source": "package veh.hmi\n"}]),
            ] {
                let params =
                    serde_json::from_value(json!({"path": path, "overlays": overlays})).unwrap();
                let result = RidlMcp::new().ridl_check(Parameters(params)).await.unwrap();
                assert_eq!(result.is_error, Some(true), "{:?}", result.content);
                let [ContentBlock::Text(text)] = result.content.as_slice() else {
                    panic!("one text block");
                };
                assert!(
                    text.text.contains(&format!(
                        "`.{extension}` is not a supported source file extension"
                    )),
                    "{}",
                    text.text
                );
            }
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    // A `path` that names a file with an unknown extension is a tool error
    // (ADR-0010 amendment of 2026-12-26), also inside a package.
    #[tokio::test]
    async fn path_mode_check_refuses_a_file_that_is_not_a_source_file() {
        let dir = std::env::temp_dir().join(format!("ridl-mcp-unknown-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("ridl.toml"),
            "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n",
        )
        .unwrap();
        let file = dir.join("demo.rdl");
        std::fs::write(&file, "package demo\n").unwrap();
        let params = serde_json::from_value(json!({"path": file.to_str().unwrap()})).unwrap();
        let result = RidlMcp::new().ridl_check(Parameters(params)).await.unwrap();
        assert_eq!(result.is_error, Some(true), "{:?}", result.content);
        let [ContentBlock::Text(text)] = result.content.as_slice() else {
            panic!("one text block");
        };
        assert!(
            text.text.contains("`.rdl` is not a RIDL extension"),
            "{}",
            text.text
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // Path mode applies the project's `[lints]` levels (ADR-0024 decisions 6
    // and 8): the fixture's root manifest sets `missing-timing = "deny"`, so
    // the member's RIDL-100 is reported as an error and counted as one.
    #[tokio::test]
    async fn path_mode_check_applies_lint_levels() {
        let path = snapshot::tests::fixture("ws-lints");
        let params = serde_json::from_value(json!({"path": path})).unwrap();
        let result = RidlMcp::new().ridl_check(Parameters(params)).await.unwrap();
        let value = result.structured_content.unwrap();
        let diagnostics = value["diagnostics"].as_array().unwrap();
        let ridl_100 = diagnostics
            .iter()
            .filter(|d| d["code"] == "RIDL-100")
            .collect::<Vec<_>>();
        assert_eq!(ridl_100.len(), 1, "{diagnostics:?}");
        assert_eq!(ridl_100[0]["severity"], "error");
        assert_eq!(ridl_100[0]["lint"], "missing-timing");
        assert_eq!(value["workspace"]["errors"], 1);
        assert_eq!(value["workspace"]["warnings"], 0);
    }

    /// The `ws-lints` fixture with `directive` on the line before its signal.
    fn directive_workspace(directive: &str) -> snapshot::tests::TempWorkspace {
        let copy = snapshot::tests::TempWorkspace::copy("ws-lints");
        let file = copy.0.join("sensor/sensor.ridl");
        let text = std::fs::read_to_string(&file).unwrap().replace(
            "  /// The current speed.\n",
            &format!("  {directive}\n  /// The current speed.\n"),
        );
        std::fs::write(&file, text).unwrap();
        copy
    }

    async fn check_path(path: &std::path::Path) -> serde_json::Value {
        let params = serde_json::from_value(json!({"path": path})).unwrap();
        let result = RidlMcp::new().ridl_check(Parameters(params)).await.unwrap();
        result.structured_content.unwrap()
    }

    fn count_code(value: &serde_json::Value, code: &str) -> usize {
        value["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| d["code"] == code)
            .count()
    }

    // Path mode reports the lint directives (ADR-0024 decisions 6 and 19): a
    // directive removes the lint the fixture's `deny` would make an error, an
    // unused one is TYPL-411, and a malformed one is TYPL-412.
    #[tokio::test]
    async fn ridl_check_path_mode_applies_directives() {
        let used = directive_workspace("// lint: allow missing-timing -- timing comes later");
        let value = check_path(&used.0).await;
        assert_eq!(count_code(&value, "RIDL-100"), 0, "{value}");
        assert_eq!(count_code(&value, "TYPL-411"), 0, "{value}");
        assert_eq!(value["workspace"]["errors"], 0, "{value}");

        let unused = directive_workspace("// lint: allow unbounded-float -- nothing to allow");
        let value = check_path(&unused.0).await;
        assert_eq!(count_code(&value, "TYPL-411"), 1, "{value}");
        assert_eq!(count_code(&value, "RIDL-100"), 1, "{value}");

        let malformed = directive_workspace("// lint: allow missing-timing");
        let value = check_path(&malformed.0).await;
        assert_eq!(count_code(&value, "TYPL-412"), 1, "{value}");
        assert_eq!(count_code(&value, "RIDL-100"), 1, "{value}");
    }

    // Nothing from a member outside the report scope is reported when the
    // path names another member: not its diagnostics, and not a report on a
    // directive of its own, used, unused or malformed.
    #[tokio::test]
    async fn ridl_check_path_mode_directive_outside_the_report_scope_draws_nothing() {
        let copy = directive_workspace("// lint: allow missing-timing -- timing comes later");
        let root = copy.0.clone();
        std::fs::write(
            root.join("ridl.toml"),
            "[workspace]\nmembers = [\"sensor\", \"other\"]\n\n[lints]\nmissing-timing = \"deny\"\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.join("other")).unwrap();
        std::fs::write(
            root.join("other/ridl.toml"),
            "[package]\nname = \"fx.other\"\nversion = \"1.0.0\"\n",
        )
        .unwrap();
        std::fs::write(
            root.join("other/other.ridl"),
            "package fx.other\n\n/// A speed reading.\ntype Speed: integer [0..300]\n\n\
             /// An untimed sensor.\ninterface Other {\n  \
             // lint: allow missing-timing -- timing comes later\n  \
             /// The current speed.\n  signal speed: Speed\n  \
             // lint: allow missing-timing\n  /// The gear.\n  signal gear: Speed @10ms\n  \
             // lint: allow unbounded-float -- nothing to allow\n  /// The rate.\n  signal rate: Speed @10ms\n}\n",
        )
        .unwrap();
        let value = check_path(&root.join("sensor")).await;
        assert_eq!(count_code(&value, "TYPL-411"), 0, "{value}");
        assert_eq!(count_code(&value, "TYPL-412"), 0, "{value}");
        assert_eq!(count_code(&value, "RIDL-100"), 0, "{value}");
        assert!(
            value["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .all(|d| !d["span"]["path"].as_str().unwrap().ends_with("other.ridl")),
            "nothing in the member outside the scope is reported: {value}"
        );
    }

    #[tokio::test]
    async fn both_modes_or_neither_is_a_tool_error() {
        for value in [
            json!({"source": "package p", "profile": "typl", "path": "."}),
            json!({}),
            json!({"source": "package p"}),
            json!({"path": ".", "profile": "typl"}),
        ] {
            let result = RidlMcp::new()
                .ridl_check(Parameters(serde_json::from_value(value).unwrap()))
                .await
                .unwrap();
            assert_eq!(result.is_error, Some(true));
            let [ContentBlock::Text(text)] = result.content.as_slice() else {
                panic!("one text block")
            };
            assert_eq!(
                text.text,
                "pass either `source` with `profile`, or `path` with optional `overlays`"
            );
        }
    }

    #[tokio::test]
    async fn source_without_profile_is_a_tool_error() {
        let result = RidlMcp::new()
            .ridl_check(Parameters(
                serde_json::from_value(json!({"source": "package p"})).unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(result.is_error, Some(true));
        let [ContentBlock::Text(text)] = result.content.as_slice() else {
            panic!("one text block");
        };
        assert_eq!(
            text.text,
            "pass either `source` with `profile`, or `path` with optional `overlays`"
        );
    }

    #[tokio::test]
    async fn source_mode_refuses_overlays() {
        for overlays in [
            json!([]),
            json!([{"path": "a.typl", "source": "package p"}]),
        ] {
            let result = RidlMcp::new()
                .ridl_check(Parameters(
                    serde_json::from_value(json!({
                        "source": "package p", "profile": "typl", "overlays": overlays
                    }))
                    .unwrap(),
                ))
                .await
                .unwrap();
            assert_eq!(result.is_error, Some(true));
            let [ContentBlock::Text(text)] = result.content.as_slice() else {
                panic!("one text block");
            };
            assert_eq!(
                text.text,
                "pass either `source` with `profile`, or `path` with optional `overlays`"
            );
        }
    }

    // The fixture deliberately has no trailing newline: with one, the parser
    // reports the missing backing type at the position past it, which is
    // line 3 column 1 rather than the end of the `type X:` line.
    const BROKEN_TYPL: &str = "package p\ntype X:";

    #[test]
    fn check_reports_an_error_for_a_broken_typl_source() {
        let output = check(&CheckParams {
            source: Some(BROKEN_TYPL.to_string()),
            profile: Some(Profile::Typl),
            path: None,
            overlays: None,
        });
        let error = output
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic["severity"] == "error")
            .expect("an error diagnostic");
        assert_eq!(error["span"]["path"], "input.typl");
        assert_eq!(error["span"]["start"]["line"], 2);
        assert_eq!(error["span"]["start"]["column"], 8);
    }

    #[test]
    fn check_output_serializes_as_a_diagnostics_array() {
        let output = check(&CheckParams {
            source: Some(BROKEN_TYPL.to_string()),
            profile: Some(Profile::Typl),
            path: None,
            overlays: None,
        });
        let value: serde_json::Value =
            serde_json::from_str(&serde_json::to_string(&output).expect("serializes"))
                .expect("valid JSON");
        let object = value.as_object().expect("a JSON object");
        assert_eq!(object.keys().collect::<Vec<_>>(), vec!["diagnostics"]);
        let first = object["diagnostics"][0]
            .as_object()
            .expect("a diagnostic object");
        let mut keys: Vec<&str> = first.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            ["code", "fixes", "labels", "message", "severity", "span"]
        );
    }

    #[test]
    fn check_selects_the_profile_from_the_parameter() {
        let source = "package p\ninterface I {}\n".to_string();
        let ridl = check(&CheckParams {
            source: Some(source.clone()),
            profile: Some(Profile::Ridl),
            path: None,
            overlays: None,
        });
        let typl = check(&CheckParams {
            source: Some(source),
            profile: Some(Profile::Typl),
            path: None,
            overlays: None,
        });
        assert!(ridl.diagnostics.iter().all(|d| d["severity"] != "error"));
        assert!(typl.diagnostics.iter().any(|d| d["severity"] == "error"));
    }

    #[test]
    fn check_parses_an_rsdl_source_under_the_rsdl_profile() {
        let component = "package p\n\ncomponent Idle {}\n".to_string();
        let rsdl = check(&CheckParams {
            source: Some(component.clone()),
            profile: Some(Profile::Rsdl),
            path: None,
            overlays: None,
        });
        let typl = check(&CheckParams {
            source: Some(component),
            profile: Some(Profile::Typl),
            path: None,
            overlays: None,
        });
        assert!(rsdl.diagnostics.iter().all(|d| d["severity"] != "error"));
        assert!(typl.diagnostics.iter().any(|d| d["severity"] == "error"));

        // rsdl reference §2: `internal` before an rsdl keyword is FORM-102.
        let internal = check(&CheckParams {
            source: Some("package p\n\ninternal component Idle {}\n".to_string()),
            profile: Some(Profile::Rsdl),
            path: None,
            overlays: None,
        });
        let error = internal
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic["severity"] == "error")
            .expect("an error diagnostic");
        assert_eq!(error["code"], "FORM-102");
        assert_eq!(error["span"]["path"], "input.rsdl");
    }

    #[test]
    fn profile_deserializes_lowercase_only() {
        assert!(serde_json::from_str::<Profile>("\"typl\"").is_ok());
        assert!(serde_json::from_str::<Profile>("\"ridl\"").is_ok());
        assert!(serde_json::from_str::<Profile>("\"rsdl\"").is_ok());
        assert!(serde_json::from_str::<Profile>("\"rxdl\"").is_err());
        assert!(serde_json::from_str::<Profile>("\"Typl\"").is_err());
    }

    #[test]
    fn the_server_announces_itself_rather_than_the_sdk() {
        let info = RidlMcp::new().get_info();
        // rmcp's own default is `Implementation::from_build_env()`, which
        // reports the SDK's crate name and version, not this crate's.
        assert_eq!(info.server_info.name, "ridl-mcp");
        assert_eq!(info.server_info.version, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn with_version_reports_the_given_version_instead_of_the_crate_version() {
        let info = RidlMcp::with_version("editor-v1.2.3").get_info();
        assert_eq!(info.server_info.name, "ridl-mcp");
        assert_eq!(info.server_info.version, "editor-v1.2.3");
    }

    #[tokio::test]
    async fn the_tool_returns_the_check_output_as_one_json_text_block() {
        let server = RidlMcp::new();
        let result = server
            .ridl_check(Parameters(CheckParams {
                source: Some(BROKEN_TYPL.to_string()),
                profile: Some(Profile::Typl),
                path: None,
                overlays: None,
            }))
            .await
            .expect("the tool succeeds");
        assert_eq!(result.is_error, Some(false));
        let [ContentBlock::Text(block)] = result.content.as_slice() else {
            panic!("expected exactly one text content block");
        };
        let value: serde_json::Value =
            serde_json::from_str(&block.text).expect("the block holds JSON");
        assert_eq!(value["diagnostics"][0]["code"], json!("FORM-101"));
        assert_eq!(value["diagnostics"][0]["span"]["path"], json!("input.typl"));
    }

    // Source mode applies a directive in the text: the lint it allows is not
    // reported, a directive is used by it, and an unused one is TYPL-411.
    #[tokio::test]
    async fn source_mode_applies_a_directive_in_the_text() {
        let source = "package p\ntype Speed: integer [0..300]\ninterface Sensor {\n  \
                      // lint: allow missing-timing -- timing comes later\n  signal speed: Speed\n  \
                      // lint: allow unbounded-float -- nothing to allow\n  signal rate: Speed @10ms\n}\n";
        let params = serde_json::from_value(json!({"source": source, "profile": "ridl"})).unwrap();
        let result = RidlMcp::new().ridl_check(Parameters(params)).await.unwrap();
        let value = result.structured_content.unwrap();
        assert_eq!(count_code(&value, "RIDL-100"), 0, "{value}");
        assert_eq!(count_code(&value, "TYPL-411"), 1, "{value}");
        assert_eq!(count_code(&value, "TYPL-412"), 0, "{value}");
    }

    #[tokio::test]
    async fn source_mode_public_wrapper_reports_positive_design_diagnostic() {
        let source = "package p\ntype Speed: km/h [0.0..250.0 step 0.5]\ntype SpeedMs: m/s [0.0..100.0 step 0.5]\nstruct First { speed: Speed }\nstruct Second { speed: Speed }\nstruct Third { speed: SpeedMs }\n";
        let result = RidlMcp::new()
            .ridl_check(Parameters(CheckParams {
                source: Some(source.into()),
                profile: Some(Profile::Ridl),
                path: None,
                overlays: None,
            }))
            .await
            .unwrap();
        assert_eq!(result.is_error, Some(false));
        let [ContentBlock::Text(block)] = result.content.as_slice() else {
            panic!("one JSON text block")
        };
        let value: serde_json::Value = serde_json::from_str(&block.text).unwrap();
        assert!(value.get("workspace").is_none());
        let diagnostics = value["diagnostics"].as_array().unwrap();
        assert!(
            !diagnostics.iter().any(|d| d["severity"] == "error"),
            "{value}"
        );
        let design = diagnostics
            .iter()
            .filter(|d| d["code"] == "TYPL-222")
            .collect::<Vec<_>>();
        assert_eq!(design.len(), 1, "{value}");
        assert_eq!(design[0]["lint"], "inconsistent-unit");
        assert_eq!(design[0]["severity"], "info");
        assert_eq!(
            design[0]["message"],
            "`speed` uses `m/s` here; elsewhere `speed` uses `km/h`"
        );
        assert_eq!(
            design[0]["span"],
            json!({"path":"input.ridl", "start":{"line":6,"column":16}, "end":{"line":6,"column":21}})
        );
        assert_eq!(
            design[0]["labels"][0]["span"],
            json!({"path":"input.ridl", "start":{"line":4,"column":16}, "end":{"line":4,"column":21}})
        );
    }

    /// The check the panic test installs: it panics on one sentinel source
    /// and is the real [`check`] on every other, so one server can show both
    /// the failed call and the call after it.
    fn check_or_panic(params: &CheckParams) -> CheckOutput {
        if params.source.as_deref() == Some("panic") {
            panic!("a checker panic driven by the test");
        }
        check(params)
    }

    /// Writes `message` as one newline-delimited JSON-RPC line.
    async fn send(writer: &mut WriteHalf<DuplexStream>, message: serde_json::Value) {
        let mut line = message.to_string();
        line.push('\n');
        writer
            .write_all(line.as_bytes())
            .await
            .expect("write to the pipe");
    }

    /// Reads the next JSON-RPC line the server wrote.
    async fn next(
        reader: &mut tokio::io::Lines<BufReader<ReadHalf<DuplexStream>>>,
    ) -> serde_json::Value {
        let line = reader
            .next_line()
            .await
            .expect("read from the pipe")
            .expect("a line before the server closes the pipe");
        serde_json::from_str(&line).expect("the server writes JSON-RPC lines")
    }

    /// One `tools/call` of `ridl_check` over `source` as typl.
    fn call(id: u32, source: &str) -> serde_json::Value {
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": {
                "name": "ridl_check",
                "arguments": { "source": source, "profile": "typl" }
            }
        })
    }

    // Without `spawn_blocking` in `ridl_check`, a panic ends the task `rmcp`
    // spawned for the request before it sends any response, so the client
    // waits for an answer that never comes: this test then fails on its
    // timeout, with the second call never made.
    #[tokio::test]
    async fn a_checker_panic_fails_that_call_and_the_server_answers_the_next() {
        tokio::time::timeout(Duration::from_secs(20), async {
            let mut server = RidlMcp::new();
            server.check = check_or_panic;
            // The server is served over one end of an in-process pipe and the
            // test speaks newline-delimited JSON-RPC on the other end: the
            // framing stdio uses, without the `client` feature of `rmcp`.
            let (server_end, client_end) = tokio::io::duplex(64 * 1024);
            let served = tokio::spawn(async move {
                let service = server
                    .serve(server_end)
                    .await
                    .expect("the initialize handshake");
                service.waiting().await.expect("the serve loop task joins")
            });
            let (client_read, mut client_write) = tokio::io::split(client_end);
            let mut responses = BufReader::new(client_read).lines();

            send(
                &mut client_write,
                json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": "initialize",
                    "params": {
                        "protocolVersion": "2025-06-18",
                        "capabilities": {},
                        "clientInfo": { "name": "lib-test", "version": "0.0.0" }
                    }
                }),
            )
            .await;
            let initialized = next(&mut responses).await;
            assert_eq!(
                initialized["result"]["serverInfo"]["name"],
                json!("ridl-mcp"),
                "{initialized}"
            );
            send(
                &mut client_write,
                json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            )
            .await;

            // The panicking call gets an error response, not silence.
            send(&mut client_write, call(2, "panic")).await;
            let failed = next(&mut responses).await;
            assert_eq!(failed["id"], json!(2), "{failed}");
            assert!(failed.get("result").is_none(), "{failed}");
            let message = failed["error"]["message"]
                .as_str()
                .unwrap_or_else(|| panic!("an error message: {failed}"));
            assert!(
                message.starts_with("the checker failed on this input"),
                "{failed}"
            );
            assert!(
                message.contains("a checker panic driven by the test"),
                "{failed}"
            );
            assert!(
                !message.contains("panicked at"),
                "no panic location in the response: {failed}"
            );

            // The server still serves: the next call is answered in full.
            send(&mut client_write, call(3, BROKEN_TYPL)).await;
            let answered = next(&mut responses).await;
            assert_eq!(answered["id"], json!(3), "{answered}");
            let text = answered["result"]["content"][0]["text"]
                .as_str()
                .unwrap_or_else(|| panic!("one text block: {answered}"));
            let output: serde_json::Value =
                serde_json::from_str(text).expect("the block holds JSON");
            assert_eq!(
                output["diagnostics"][0]["code"],
                json!("FORM-101"),
                "{answered}"
            );

            // Closing the write side is the host closing stdin: a clean end.
            client_write.shutdown().await.expect("close the pipe");
            let reason = served.await.expect("the server task joins");
            assert!(matches!(reason, QuitReason::Closed), "{reason:?}");
        })
        .await
        .expect("the test did not finish within the timeout");
    }

    // A formatted panic, such as an index out of bounds or `expect`, carries a
    // `String` payload, not a `&str`: the message must reach the client for
    // both.
    #[tokio::test]
    async fn a_checker_failure_reports_a_formatted_panic_message() {
        let index = 7;
        let join_error = tokio::task::spawn_blocking(move || {
            panic!("formatted panic at index {index}");
        })
        .await
        .expect_err("a panicking task fails to join");
        let error = checker_failed(join_error);
        assert_eq!(
            error.message,
            "the checker failed on this input: formatted panic at index 7"
        );
    }

    #[tokio::test]
    async fn a_checker_failure_reports_a_literal_panic_message() {
        let join_error = tokio::task::spawn_blocking(|| {
            panic!("a literal panic");
        })
        .await
        .expect_err("a panicking task fails to join");
        assert_eq!(
            checker_failed(join_error).message,
            "the checker failed on this input: a literal panic"
        );
    }

    #[test]
    fn a_closed_transport_is_a_clean_end() {
        assert!(outcome(QuitReason::Closed).is_ok());
    }

    #[test]
    fn a_cancelled_service_is_a_clean_end() {
        assert!(outcome(QuitReason::Cancelled).is_ok());
    }

    // `QuitReason::JoinError` cannot be provoked through the server: `rmcp`
    // produces it only when a task sending a server-initiated request to the
    // client fails to join, and this server sends none. The variant is built
    // here from a real `JoinError`, which has no constructor but is what the
    // handle of a panicking task yields.
    #[tokio::test]
    async fn a_failed_session_task_is_an_error() {
        let join_error = tokio::spawn(async {
            panic!("a task failure driven by the test");
        })
        .await
        .expect_err("a panicking task fails to join");
        let err = outcome(QuitReason::JoinError(join_error)).expect_err("a failure");
        assert!(
            err.to_string().contains("the MCP session task failed"),
            "{err}"
        );
    }

    #[test]
    fn the_advertised_schema_offers_only_the_three_profiles() {
        let server = RidlMcp::new();
        let tools = server.tool_router.list_all();
        let tool = tools.first().expect("one tool");
        let schema = serde_json::to_value(&*tool.input_schema).expect("the schema serializes");
        assert_eq!(
            schema["$defs"]["Profile"]["enum"],
            json!(["typl", "ridl", "rsdl"])
        );
        assert!(schema.get("required").is_none());
        let mut properties = schema["properties"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>();
        properties.sort();
        assert_eq!(properties, ["overlays", "path", "profile", "source"]);
    }
}
