//! Integration tests driving the server over an in-memory
//! `lsp_server::Connection`: the full
//! initialize → didOpen → publishDiagnostics → didChange → shutdown
//! conversation, with the client side scripted by the test.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use lsp_server::{Connection, Message, Notification, Request, RequestId, Response};
use lsp_types as lt;
use lsp_types::notification::Notification as _;
use ridl_lsp::convert::path_to_uri;

/// A file with a duration literal inside a range constraint: the parser
/// reports FORM-101 (`expected `]``) and TYPL-302 (duration in a typl
/// context) on the `10ms` token — line 1, UTF-16 columns 24..28.
const BROKEN: &str = "package demo\ntype Speed: integer [0..10ms]\n";

/// A unique directory under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let mut path = std::env::temp_dir();
        path.push(format!(
            "ridl-lsp-{label}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst),
        ));
        std::fs::create_dir_all(&path).expect("create the temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn write(&self, relative: &str, text: &str) -> PathBuf {
        let path = self.0.join(relative);
        std::fs::write(&path, text).expect("write the fixture file");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn uri_of(path: &Path) -> lt::Uri {
    path_to_uri(path.to_str().expect("fixture paths are UTF-8"))
        .expect("fixture paths are absolute")
}

fn recv(client: &Connection) -> Message {
    client
        .receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("the server answers within the timeout")
}

/// Receives until the next `textDocument/publishDiagnostics` for `uri`.
fn next_publish(client: &Connection, uri: &lt::Uri) -> lt::PublishDiagnosticsParams {
    loop {
        if let Message::Notification(notification) = recv(client)
            && notification.method == lt::notification::PublishDiagnostics::METHOD
        {
            let params: lt::PublishDiagnosticsParams =
                serde_json::from_value(notification.params).expect("valid publish params");
            if params.uri.as_str() == uri.as_str() {
                return params;
            }
        }
    }
}

/// Receives until the next response, skipping notifications.
fn next_response(client: &Connection) -> Response {
    loop {
        if let Message::Response(response) = recv(client) {
            return response;
        }
    }
}

fn notify<N: lt::notification::Notification>(client: &Connection, params: N::Params) {
    client
        .sender
        .send(Notification::new(N::METHOD.to_string(), params).into())
        .expect("the server side is connected");
}

fn request<R: lt::request::Request>(client: &Connection, id: i32, params: R::Params) {
    client
        .sender
        .send(Request::new(RequestId::from(id), R::METHOD.to_string(), params).into())
        .expect("the server side is connected");
}

/// Performs the initialize handshake and returns the advertised capabilities.
fn initialize(client: &Connection, root: Option<lt::Uri>) -> lt::ServerCapabilities {
    let params = lt::InitializeParams {
        workspace_folders: root.map(|uri| {
            vec![lt::WorkspaceFolder {
                uri,
                name: "fixture".to_string(),
            }]
        }),
        ..Default::default()
    };
    request::<lt::request::Initialize>(client, 1, params);
    notify::<lt::notification::Initialized>(client, lt::InitializedParams {});
    let response = next_response(client);
    let result: lt::InitializeResult =
        serde_json::from_value(response.response_result.expect("initialize succeeds"))
            .expect("a valid InitializeResult");
    result.capabilities
}

fn shut_down(client: &Connection, id: i32) {
    request::<lt::request::Shutdown>(client, id, ());
    let response = next_response(client);
    assert!(response.response_result.is_ok(), "shutdown succeeds");
    notify::<lt::notification::Exit>(client, ());
}

/// The diagnostics other than TYPL-406 (`missing-docs`), which [`codes`]
/// leaves out too.
fn without_missing_docs(diagnostics: &[lt::Diagnostic]) -> Vec<&lt::Diagnostic> {
    diagnostics
        .iter()
        .filter(|diagnostic| {
            diagnostic.code != Some(lt::NumberOrString::String("TYPL-406".to_string()))
        })
        .collect()
}

fn codes(diagnostics: &[lt::Diagnostic]) -> Vec<&str> {
    diagnostics
        .iter()
        .map(|diagnostic| match &diagnostic.code {
            Some(lt::NumberOrString::String(code)) => code.as_str(),
            other => panic!("expected a string code, got {other:?}"),
        })
        // TYPL-406 (`missing-docs`) is left out: most fixtures here leave
        // their items undocumented.
        .filter(|code| *code != "TYPL-406")
        .collect()
}

fn range(start: (u32, u32), end: (u32, u32)) -> lt::Range {
    lt::Range {
        start: lt::Position {
            line: start.0,
            character: start.1,
        },
        end: lt::Position {
            line: end.0,
            character: end.1,
        },
    }
}

fn pos(line: u32, character: u32) -> lt::Position {
    lt::Position { line, character }
}

fn text_position(uri: lt::Uri, position: lt::Position) -> lt::TextDocumentPositionParams {
    lt::TextDocumentPositionParams {
        text_document: lt::TextDocumentIdentifier { uri },
        position,
    }
}

/// Sends a hover request and returns the parsed result.
fn hover_at(
    client: &Connection,
    id: i32,
    uri: lt::Uri,
    position: lt::Position,
) -> Option<lt::Hover> {
    request::<lt::request::HoverRequest>(
        client,
        id,
        lt::HoverParams {
            text_document_position_params: text_position(uri, position),
            work_done_progress_params: Default::default(),
        },
    );
    let response = next_response(client);
    serde_json::from_value(response.response_result.expect("hover succeeds"))
        .expect("a valid hover result")
}

/// Sends a goto-definition request and returns the parsed result.
fn definition_at(
    client: &Connection,
    id: i32,
    uri: lt::Uri,
    position: lt::Position,
) -> Option<lt::GotoDefinitionResponse> {
    request::<lt::request::GotoDefinition>(
        client,
        id,
        lt::GotoDefinitionParams {
            text_document_position_params: text_position(uri, position),
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        },
    );
    let response = next_response(client);
    serde_json::from_value(response.response_result.expect("definition succeeds"))
        .expect("a valid definition result")
}

/// Sends a references request and returns the parsed result.
fn references_at(
    client: &Connection,
    id: i32,
    uri: lt::Uri,
    position: lt::Position,
    include_declaration: bool,
) -> Option<Vec<lt::Location>> {
    request::<lt::request::References>(
        client,
        id,
        lt::ReferenceParams {
            text_document_position: text_position(uri, position),
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
            context: lt::ReferenceContext {
                include_declaration,
            },
        },
    );
    let response = next_response(client);
    serde_json::from_value(response.response_result.expect("references succeed"))
        .expect("a valid references result")
}

/// The two-member fixture workspace: `veh.common` declares `Speed` (a
/// unit-typed, constrained type with a doc comment), the constant `MAX_SPEED`
/// used as a range bound in `Cruise`, and a `Gearbox` struct with a reserved
/// tombstone between its two fields; `app` imports and uses `veh.common.Speed`.
const VEH_COMMON: &str = "package veh.common\n\
/// Vehicle speed over ground\n\
type Speed: km/h [0.0..250.0 step 0.5]\n\
const MAX_SPEED: float = 250.0\n\
type Cruise: float [0.0..MAX_SPEED step 0.5]\n\
struct Gearbox { primary: Speed, reserved oldRatio, secondary: Speed }\n";

const APP: &str = "package app\n\
import veh.common.Speed\n\
struct Cabin { primary: Speed }\n";

/// Writes the two-member workspace to `dir` and returns the two file URIs.
fn write_workspace(dir: &TempDir) -> (lt::Uri, lt::Uri) {
    write_workspace_in(dir, "")
}

/// Writes the two-member workspace under `prefix` inside `dir` (`""` for the
/// directory itself, or a relative path ending in `/`) and returns the two
/// file URIs.
fn write_workspace_in(dir: &TempDir, prefix: &str) -> (lt::Uri, lt::Uri) {
    std::fs::create_dir_all(dir.path().join(prefix)).expect("create the workspace root");
    dir.write(
        &format!("{prefix}ridl.toml"),
        "[workspace]\nmembers = [\"veh-common\", \"app\"]\n",
    );
    std::fs::create_dir_all(dir.path().join(format!("{prefix}veh-common")))
        .expect("create veh-common");
    std::fs::create_dir_all(dir.path().join(format!("{prefix}app"))).expect("create app");
    dir.write(
        &format!("{prefix}veh-common/ridl.toml"),
        "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n",
    );
    let veh = dir.write(&format!("{prefix}veh-common/lib.typl"), VEH_COMMON);
    dir.write(
        &format!("{prefix}app/ridl.toml"),
        "[package]\nname = \"app\"\nversion = \"1.0.0\"\n",
    );
    let app = dir.write(&format!("{prefix}app/lib.typl"), APP);
    (uri_of(&veh), uri_of(&app))
}

/// The server thread's join handle: it returns the server loop's result.
type ServerThread = std::thread::JoinHandle<
    Result<ridl_lsp::server::SessionEnd, Box<dyn std::error::Error + Send + Sync>>,
>;

/// Spawns the server over an in-memory connection loaded at `root`.
fn start(root: lt::Uri) -> (Connection, ServerThread) {
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, Some(root));
    (client, server)
}

/// Hover on `Speed` shows its unit, range, derived width, and doc comment,
/// read across the package boundary from `veh.common`'s IR.
#[test]
fn hover_on_a_type_reference_shows_unit_range_width_and_doc() {
    let dir = TempDir::new("hover");
    let (_veh, app) = write_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    // `primary: Speed` on line 2 of `app/lib.typl`; the `Speed` reference
    // starts at UTF-16 column 24.
    let hover = hover_at(&client, 10, app, pos(2, 26)).expect("Speed has hover content");
    let value = match hover.contents {
        lt::HoverContents::Markup(markup) => {
            assert_eq!(markup.kind, lt::MarkupKind::Markdown);
            markup.value
        }
        other => panic!("expected markdown hover, got {other:?}"),
    };
    assert!(
        value.contains("veh.common.Speed"),
        "qualified name: {value}"
    );
    assert!(value.contains("km/h"), "canonical unit: {value}");
    // The checker stores canonical decimals, so `0.0..250.0` reads `0..250`.
    assert!(value.contains("[0..250 step 0.5]"), "constraint: {value}");
    assert!(value.contains("f32"), "derived wire width: {value}");
    assert!(
        value.contains("Vehicle speed over ground"),
        "doc comment: {value}",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Goto-definition on the `Speed` reference in `app` jumps to its declaration
/// in `veh.common` — resolved across the package boundary through the import.
#[test]
fn goto_definition_crosses_the_package_boundary() {
    let dir = TempDir::new("goto");
    let (veh, app) = write_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let response =
        definition_at(&client, 10, app, pos(2, 26)).expect("Speed resolves to a definition");
    let location = match response {
        lt::GotoDefinitionResponse::Scalar(location) => location,
        other => panic!("expected a single location, got {other:?}"),
    };
    assert_eq!(
        location.uri.as_str(),
        veh.as_str(),
        "definition is in veh.common's file",
    );
    // `type Speed` on line 2 of `veh-common/lib.typl`: the name spans columns
    // 5..10.
    assert_eq!(
        location.range,
        range((2, 5), (2, 10)),
        "the `Speed` name span"
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Find-references on the constant `MAX_SPEED` finds its use inside the
/// `Cruise` range constraint — a resolved reference, not a textual match.
#[test]
fn find_references_finds_a_constant_bound_reference() {
    let dir = TempDir::new("refs");
    let (veh, _app) = write_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    // `const MAX_SPEED` on line 3 of `veh-common/lib.typl`: the name starts at
    // column 6.
    let locations = references_at(&client, 10, veh.clone(), pos(3, 8), false)
        .expect("MAX_SPEED resolves to a symbol");
    assert_eq!(locations.len(), 1, "one reference, got: {locations:?}");
    assert_eq!(locations[0].uri.as_str(), veh.as_str());
    // `[0.0..MAX_SPEED step 0.5]` on line 4: `MAX_SPEED` spans columns 25..34.
    assert_eq!(
        locations[0].range,
        range((4, 25), (4, 34)),
        "the reference inside the constraint",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on a struct field shows its derived ordinal (general form §6.3).
#[test]
fn hover_on_a_struct_field_shows_its_ordinal() {
    let dir = TempDir::new("ordinal");
    let (veh, _app) = write_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    // `struct Gearbox { primary: Speed, reserved oldRatio, secondary: Speed }`
    // on line 5: `secondary` starts at column 52. It is the third slot — the
    // reserved tombstone between the two fields keeps ordinal 2, so `secondary`
    // is ordinal 3. This pins that hover counts reserved slots.
    let hover = hover_at(&client, 10, veh, pos(5, 54)).expect("the field has hover content");
    let value = match hover.contents {
        lt::HoverContents::Markup(markup) => markup.value,
        other => panic!("expected markdown hover, got {other:?}"),
    };
    assert!(value.contains("secondary"), "names the field: {value}");
    assert!(
        value.contains("#3"),
        "shows the tombstone-counted ordinal: {value}"
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Opens a standalone overlay from `text` and returns the hover markdown at
/// `position`, or `None`.
fn open_and_hover(
    client: &Connection,
    id: i32,
    uri: &lt::Uri,
    text: &str,
    position: lt::Position,
) -> Option<String> {
    notify::<lt::notification::DidOpenTextDocument>(
        client,
        lt::DidOpenTextDocumentParams {
            text_document: lt::TextDocumentItem {
                uri: uri.clone(),
                language_id: "ridl".to_string(),
                version: 0,
                text: text.to_string(),
            },
        },
    );
    hover_at(client, id, uri.clone(), position).map(|hover| match hover.contents {
        lt::HoverContents::Markup(markup) => markup.value,
        other => panic!("expected markdown hover, got {other:?}"),
    })
}

/// Closing and reopening an overlay with shifted text still hovers at the new
/// position: the cached line table is dropped on close, so the reopened
/// document's positions map through its own text (IMPORTANT-1 regression).
#[test]
fn reopening_a_shifted_overlay_hovers_at_the_new_position() {
    let uri = path_to_uri("/ridl-lsp-reopen/solo.typl").expect("an absolute synthetic path");

    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);

    // First open: `type Widget` is on line 1; hover lands on the declaration.
    let first = "package solo\ntype Widget: integer [0..10]\n";
    let before = open_and_hover(&client, 10, &uri, first, pos(1, 7)).expect("Widget hovers");
    assert!(
        before.contains("Widget"),
        "first hover names Widget: {before}"
    );

    notify::<lt::notification::DidCloseTextDocument>(
        &client,
        lt::DidCloseTextDocumentParams {
            text_document: lt::TextDocumentIdentifier { uri: uri.clone() },
        },
    );

    // Reopen the same path with a blank leading line, so `type Widget` is now
    // on line 2. Hovering there must still land — a stale line table would map
    // this position through the old text and miss.
    let shifted = "\npackage solo\ntype Widget: integer [0..10]\n";
    let after = open_and_hover(&client, 11, &uri, shifted, pos(2, 7))
        .expect("Widget still hovers after the shift");
    assert!(
        after.contains("Widget"),
        "reopened hover names Widget: {after}"
    );

    shut_down(&client, 12);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover renders an open-start (`[..100]`) and an open-end (`[0..]`) range —
/// the checker lowers each with one bound absent, and hover must still show the
/// constraint (IMPORTANT-2 regression; ADR-0004 §10).
#[test]
fn hover_renders_open_ended_ranges() {
    let uri = path_to_uri("/ridl-lsp-edge/edge.typl").expect("an absolute synthetic path");

    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);

    let text = "package edge\ntype Partial: integer [..100]\ntype Lower: integer [0..]\n";
    notify::<lt::notification::DidOpenTextDocument>(
        &client,
        lt::DidOpenTextDocumentParams {
            text_document: lt::TextDocumentItem {
                uri: uri.clone(),
                language_id: "ridl".to_string(),
                version: 0,
                text: text.to_string(),
            },
        },
    );

    // `type Partial` on line 1: the name starts at column 5.
    let partial = hover_at(&client, 10, uri.clone(), pos(1, 7))
        .expect("Partial hovers")
        .contents;
    let partial = match partial {
        lt::HoverContents::Markup(markup) => markup.value,
        other => panic!("expected markdown hover, got {other:?}"),
    };
    assert!(
        partial.contains("[..100]"),
        "open-start range is shown: {partial}",
    );

    // `type Lower` on line 2: the name starts at column 5.
    let lower = hover_at(&client, 11, uri.clone(), pos(2, 7))
        .expect("Lower hovers")
        .contents;
    let lower = match lower {
        lt::HoverContents::Markup(markup) => markup.value,
        other => panic!("expected markdown hover, got {other:?}"),
    };
    assert!(lower.contains("[0..]"), "open-end range is shown: {lower}",);

    shut_down(&client, 12);
    server.join().expect("thread joins").expect("clean exit");
}

/// Two packages each declare `Speed`; find-references on one package's `Speed`
/// returns only that package's own reference, never the other's — the
/// name-resolution property T24 rename depends on (MINOR-5).
#[test]
fn find_references_does_not_cross_a_name_collision() {
    let dir = TempDir::new("collision");
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"alpha\", \"beta\"]\n",
    );
    std::fs::create_dir_all(dir.path().join("alpha")).expect("create alpha");
    std::fs::create_dir_all(dir.path().join("beta")).expect("create beta");
    dir.write(
        "alpha/ridl.toml",
        "[package]\nname = \"alpha\"\nversion = \"1.0.0\"\n",
    );
    let alpha = dir.write(
        "alpha/lib.typl",
        "package alpha\ntype Speed: km/h\nstruct A { primary: Speed }\n",
    );
    dir.write(
        "beta/ridl.toml",
        "[package]\nname = \"beta\"\nversion = \"1.0.0\"\n",
    );
    let beta = dir.write(
        "beta/lib.typl",
        "package beta\ntype Speed: m/s\nstruct B { primary: Speed }\n",
    );
    let alpha_uri = uri_of(&alpha);
    let beta_uri = uri_of(&beta);
    let (client, server) = start(uri_of(dir.path()));

    // `type Speed` on line 1 of `alpha/lib.typl`: the name starts at column 5.
    let locations = references_at(&client, 10, alpha_uri.clone(), pos(1, 7), false)
        .expect("alpha's Speed resolves");
    assert_eq!(
        locations.len(),
        1,
        "only alpha's reference, got: {locations:?}"
    );
    assert_eq!(
        locations[0].uri.as_str(),
        alpha_uri.as_str(),
        "the reference is in alpha, not beta",
    );
    assert_ne!(
        locations[0].uri.as_str(),
        beta_uri.as_str(),
        "beta's identically named Speed is not a reference to alpha's",
    );
    // `struct A { primary: Speed }` on line 2: `Speed` spans columns 20..25.
    assert_eq!(locations[0].range, range((2, 20), (2, 25)));

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// The full conversation over a loaded workspace: initialize advertises
/// incremental sync and quick-fix code actions; opening the broken file
/// publishes the two parser codes with correct ranges; an incremental edit
/// that removes the `ms` suffix publishes an empty list; a code-action
/// request answers (no fix-it-carrying diagnostic exists yet, so the list is
/// empty); shutdown ends the loop.
#[test]
fn diagnostics_and_code_actions_over_an_in_memory_connection() {
    let dir = TempDir::new("workspace");
    dir.write(
        "ridl.toml",
        "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n",
    );
    let file = dir.write("demo.typl", BROKEN);
    let root_uri = uri_of(dir.path());
    let file_uri = uri_of(&file);

    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));

    let capabilities = initialize(&client, Some(root_uri));
    assert_eq!(
        capabilities.text_document_sync,
        Some(lt::TextDocumentSyncCapability::Options(
            lt::TextDocumentSyncOptions {
                open_close: Some(true),
                change: Some(lt::TextDocumentSyncKind::INCREMENTAL),
                ..Default::default()
            }
        )),
        "the server advertises incremental text sync",
    );
    match &capabilities.code_action_provider {
        Some(lt::CodeActionProviderCapability::Options(options)) => assert_eq!(
            options.code_action_kinds.as_deref(),
            Some(
                [
                    lt::CodeActionKind::QUICKFIX,
                    lt::CodeActionKind::REFACTOR_REWRITE
                ]
                .as_slice()
            ),
            "the server advertises quick fixes and workspace pin actions",
        ),
        other => panic!("expected code action options, got {other:?}"),
    }

    // The initial load already analyzed the workspace: the broken file's
    // diagnostics arrive without the file being open.
    let initial = next_publish(&client, &file_uri);
    assert_eq!(codes(&initial.diagnostics), vec!["FORM-101", "TYPL-302"]);

    // Opening the file (same text as disk) republishes the same findings.
    notify::<lt::notification::DidOpenTextDocument>(
        &client,
        lt::DidOpenTextDocumentParams {
            text_document: lt::TextDocumentItem {
                uri: file_uri.clone(),
                language_id: "ridl".to_string(),
                version: 0,
                text: BROKEN.to_string(),
            },
        },
    );
    let opened = next_publish(&client, &file_uri);
    assert_eq!(codes(&opened.diagnostics), vec!["FORM-101", "TYPL-302"]);
    for diagnostic in without_missing_docs(&opened.diagnostics) {
        assert_eq!(
            diagnostic.range,
            range((1, 24), (1, 28)),
            "both diagnostics point at the `10ms` token",
        );
        assert_eq!(diagnostic.severity, Some(lt::DiagnosticSeverity::ERROR));
        assert_eq!(diagnostic.source.as_deref(), Some("ridl"));
    }

    // A code-action request answers; no current diagnostic carries a fix-it,
    // so the list is empty (the conversion itself is unit-tested against a
    // synthetic fix-it in `convert`).
    request::<lt::request::CodeActionRequest>(
        &client,
        2,
        lt::CodeActionParams {
            text_document: lt::TextDocumentIdentifier {
                uri: file_uri.clone(),
            },
            range: range((1, 24), (1, 28)),
            context: lt::CodeActionContext::default(),
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        },
    );
    let actions = next_response(&client);
    assert_eq!(
        actions.response_result.expect("code actions succeed"),
        serde_json::json!([]),
        "no fix-it-carrying diagnostic exists, so no quick fix is offered",
    );

    // An incremental change deleting `ms` fixes the file: the next publish
    // for it carries an empty list.
    notify::<lt::notification::DidChangeTextDocument>(
        &client,
        lt::DidChangeTextDocumentParams {
            text_document: lt::VersionedTextDocumentIdentifier {
                uri: file_uri.clone(),
                version: 1,
            },
            content_changes: vec![lt::TextDocumentContentChangeEvent {
                range: Some(range((1, 26), (1, 28))),
                range_length: None,
                text: String::new(),
            }],
        },
    );
    let fixed = next_publish(&client, &file_uri);
    assert_eq!(
        without_missing_docs(&fixed.diagnostics),
        Vec::<&lt::Diagnostic>::new(),
        "the fixed file publishes no diagnostic other than TYPL-406",
    );

    shut_down(&client, 3);
    server
        .join()
        .expect("the server thread joins")
        .expect("the server loop exits cleanly");
}

/// A file opened outside any workspace (no root, nothing on disk) becomes a
/// standalone overlay: its unsaved buffer is analyzed, and closing it clears
/// its diagnostics.
#[test]
fn a_standalone_overlay_file_is_analyzed_from_its_buffer() {
    let file_uri =
        path_to_uri("/ridl-lsp-nowhere/lonely.typl").expect("an absolute synthetic path");

    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));

    initialize(&client, None);

    notify::<lt::notification::DidOpenTextDocument>(
        &client,
        lt::DidOpenTextDocumentParams {
            text_document: lt::TextDocumentItem {
                uri: file_uri.clone(),
                language_id: "ridl".to_string(),
                version: 0,
                text: BROKEN.to_string(),
            },
        },
    );
    let opened = next_publish(&client, &file_uri);
    assert_eq!(
        codes(&opened.diagnostics),
        vec!["FORM-101", "TYPL-302"],
        "the unsaved buffer is analyzed without touching the filesystem",
    );

    notify::<lt::notification::DidCloseTextDocument>(
        &client,
        lt::DidCloseTextDocumentParams {
            text_document: lt::TextDocumentIdentifier {
                uri: file_uri.clone(),
            },
        },
    );
    let closed = next_publish(&client, &file_uri);
    assert_eq!(
        closed.diagnostics,
        Vec::new(),
        "closing a standalone overlay clears its diagnostics",
    );

    shut_down(&client, 2);
    server
        .join()
        .expect("the server thread joins")
        .expect("the server loop exits cleanly");
}

// ==========================================================================
// Issue #384 — a root with no `ridl.toml` at or above it
// ==========================================================================

/// Receives until the next `window/showMessage` and returns its params.
fn next_show_message(client: &Connection) -> lt::ShowMessageParams {
    loop {
        if let Message::Notification(notification) = recv(client)
            && notification.method == lt::notification::ShowMessage::METHOD
        {
            return serde_json::from_value(notification.params).expect("valid showMessage params");
        }
    }
}

/// Sends a hover request as a marker and returns every `window/showMessage`
/// the server sent before answering it. The loop handles messages in order,
/// so these are all the messages the earlier notifications caused.
fn show_messages_before_answer(client: &Connection, id: i32) -> Vec<lt::ShowMessageParams> {
    let marker = path_to_uri("/ridl-lsp-nowhere/marker.typl").expect("an absolute path");
    request::<lt::request::HoverRequest>(
        client,
        id,
        lt::HoverParams {
            text_document_position_params: text_position(marker, pos(0, 0)),
            work_done_progress_params: Default::default(),
        },
    );
    let mut shown = Vec::new();
    loop {
        match recv(client) {
            Message::Response(_) => return shown,
            Message::Notification(notification)
                if notification.method == lt::notification::ShowMessage::METHOD =>
            {
                shown.push(
                    serde_json::from_value(notification.params).expect("valid showMessage params"),
                );
            }
            _ => {}
        }
    }
}

/// A root with a `ridl.toml` loads at initialize and shows no message.
#[test]
fn a_root_with_a_manifest_shows_no_message() {
    let dir = TempDir::new("manifest-root");
    write_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    assert_eq!(show_messages_before_answer(&client, 2), Vec::new());

    shut_down(&client, 3);
    server.join().expect("thread joins").expect("clean exit");
}

/// An editor opened one directory above the `ridl.toml` root (issue #384):
/// the failed load is shown to the user, with the root that was searched and
/// the loader's own reason, instead of being dropped.
#[test]
fn a_root_with_no_manifest_shows_the_load_error() {
    let dir = TempDir::new("no-manifest");
    write_workspace_in(&dir, "project/");
    let root_text = dir.path().display().to_string();
    let (client, server) = start(uri_of(dir.path()));

    let shown = next_show_message(&client);
    assert_eq!(shown.typ, lt::MessageType::WARNING);
    assert!(
        shown
            .message
            .contains(&format!("no `ridl.toml` found at or above `{root_text}`")),
        "the message carries the loader's reason and the searched root: {}",
        shown.message,
    );

    shut_down(&client, 2);
    server.join().expect("thread joins").expect("clean exit");
}

/// The cabin file of [`write_demo_package`], in the subpackage `demo.sub`:
/// `Speed` on line 2 starts at UTF-16 column 24.
const CABIN: &str = "package demo.sub\nimport demo.Speed\nstruct Cabin { primary: Speed }\n";

/// Writes the manifest of package `demo` under `project/`: `types.typl`
/// declares `Speed`, and `sub/cabin.typl`, one directory below the manifest
/// in the subpackage `demo.sub`, imports and uses it. Returns the two file
/// URIs.
fn write_demo_package(dir: &TempDir) -> (lt::Uri, lt::Uri) {
    std::fs::create_dir_all(dir.path().join("project/sub")).expect("create project/sub");
    dir.write(
        "project/ridl.toml",
        "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n",
    );
    let types = dir.write(
        "project/types.typl",
        "package demo\ntype Speed: km/h [0.0..250.0 step 0.5]\n",
    );
    let cabin = dir.write("project/sub/cabin.typl", CABIN);
    (uri_of(&types), uri_of(&cabin))
}

/// A client that sends no root folder: the first opened file under a
/// `ridl.toml` loads that workspace, and no message is shown.
#[test]
fn with_no_root_the_first_opened_file_loads_its_workspace() {
    let dir = TempDir::new("lazy-no-root");
    let (types, cabin) = write_demo_package(&dir);
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);

    did_open(&client, &cabin, CABIN);
    assert_eq!(show_messages_before_answer(&client, 2), Vec::new());
    let response =
        definition_at(&client, 3, cabin, pos(2, 26)).expect("Speed resolves to a definition");
    let lt::GotoDefinitionResponse::Scalar(location) = response else {
        panic!("expected a single location, got {response:?}");
    };
    assert_eq!(location.uri.as_str(), types.as_str());

    shut_down(&client, 4);
    server.join().expect("thread joins").expect("clean exit");
}

/// With no workspace loaded at initialize, the first opened file under a
/// `ridl.toml` loads that workspace (issue #384): from a file one directory
/// below the manifest, an import of a type declared beside the manifest
/// resolves, and goto-definition follows it. A file opened earlier with no
/// manifest above it shows no message, stays a standalone overlay, and does
/// not stop the later load.
#[test]
fn the_first_opened_file_under_a_manifest_loads_its_workspace() {
    let dir = TempDir::new("lazy-root");
    let (types, cabin) = write_demo_package(&dir);
    let scratch = uri_of(&dir.write("scratch.typl", BROKEN));
    let (client, server) = start(uri_of(dir.path()));
    assert_eq!(next_show_message(&client).typ, lt::MessageType::WARNING);

    did_open(&client, &scratch, BROKEN);
    assert_eq!(
        show_messages_before_answer(&client, 2),
        Vec::new(),
        "a file with no `ridl.toml` above it is not a load error",
    );

    // A clean file gets no publish, so the goto-definition answer is what
    // shows the load happened: as a standalone overlay, `Speed` in this file
    // resolves to nothing.
    did_open(&client, &cabin, CABIN);
    let reopened = next_publish(&client, &scratch);
    assert_eq!(
        codes(&reopened.diagnostics),
        vec!["FORM-101", "TYPL-302"],
        "the earlier file is still analyzed as a standalone overlay",
    );
    let response =
        definition_at(&client, 10, cabin, pos(2, 26)).expect("Speed resolves to a definition");
    let lt::GotoDefinitionResponse::Scalar(location) = response else {
        panic!("expected a single location, got {response:?}");
    };
    assert_eq!(location.uri.as_str(), types.as_str());

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// A `didOpen` that finds a `ridl.toml` it cannot load (here, a manifest that
/// is not UTF-8) shows the loader's error with the opened file's path,
/// instead of dropping it. A second `didOpen` that fails the same way does
/// not show it again; a failure under another manifest is shown.
#[test]
fn an_unloadable_manifest_above_an_opened_file_shows_the_error_once() {
    let dir = TempDir::new("lazy-bad-manifest");
    std::fs::create_dir_all(dir.path().join("project")).expect("create project");
    std::fs::write(dir.path().join("project/ridl.toml"), [0xff, 0xfe]).expect("write the manifest");
    let first = dir.write("project/first.typl", BROKEN);
    let second = dir.write("project/second.typl", BROKEN);
    std::fs::create_dir_all(dir.path().join("other")).expect("create other");
    std::fs::write(dir.path().join("other/ridl.toml"), [0xff, 0xfe]).expect("write the manifest");
    let third = dir.write("other/third.typl", BROKEN);
    let (client, server) = start(uri_of(dir.path()));
    assert_eq!(next_show_message(&client).typ, lt::MessageType::WARNING);

    did_open(&client, &uri_of(&first), BROKEN);
    let shown = show_messages_before_answer(&client, 2);
    assert_eq!(shown.len(), 1, "one message: {shown:?}");
    assert_eq!(shown[0].typ, lt::MessageType::ERROR);
    assert!(
        shown[0].message.starts_with(&format!(
            "ridl-lsp could not load the workspace of `{}`: ",
            first.display()
        )),
        "the message names the opened file: {}",
        shown[0].message,
    );

    did_open(&client, &uri_of(&second), BROKEN);
    assert_eq!(show_messages_before_answer(&client, 3), Vec::new());

    did_open(&client, &uri_of(&third), BROKEN);
    let shown = show_messages_before_answer(&client, 4);
    assert_eq!(shown.len(), 1, "one message: {shown:?}");
    assert!(
        shown[0].message.contains(&third.display().to_string()),
        "the message names the third file: {}",
        shown[0].message,
    );

    shut_down(&client, 5);
    server.join().expect("thread joins").expect("clean exit");
}

/// The hover markdown on `Speed` in `app/lib.typl` of [`write_workspace`].
fn hover_on_app_speed(client: &Connection, id: i32, app: lt::Uri) -> String {
    let hover = hover_at(client, id, app, pos(2, 26)).expect("Speed has hover content");
    match hover.contents {
        lt::HoverContents::Markup(markup) => markup.value,
        other => panic!("expected markdown hover, got {other:?}"),
    }
}

/// A file in a workspace member loads the member's workspace (ADR-0002 §4,
/// issue #529), so its import of the sibling member `veh.common` resolves:
/// whether the editor is opened at the member directory, or the client sends
/// no root and the member file is the first one opened.
#[test]
fn a_member_file_resolves_an_import_of_a_sibling_member() {
    let dir = TempDir::new("member-sibling");
    let (_veh, app) = write_workspace(&dir);

    let (client, server) = start(uri_of(&dir.path().join("app")));
    did_open(&client, &app, APP);
    let value = hover_on_app_speed(&client, 2, app.clone());
    assert!(
        value.contains("Vehicle speed over ground"),
        "the doc of the sibling's type: {value}",
    );
    shut_down(&client, 3);
    server.join().expect("thread joins").expect("clean exit");

    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);
    did_open(&client, &app, APP);
    let value = hover_on_app_speed(&client, 2, app);
    assert!(
        value.contains("Vehicle speed over ground"),
        "the doc of the sibling's type: {value}",
    );
    shut_down(&client, 3);
    server.join().expect("thread joins").expect("clean exit");
}

/// The editor is opened at a workspace member whose root `ridl.toml` cannot
/// be read: the load error is shown once, at initialize, and names the root
/// manifest; opening a member file does not show it again.
#[test]
fn a_member_with_an_unparsable_root_manifest_shows_one_error() {
    let dir = TempDir::new("member-bad-root");
    std::fs::write(dir.path().join("ridl.toml"), [0xff, 0xfe]).expect("write the manifest");
    std::fs::create_dir_all(dir.path().join("app")).expect("create app");
    dir.write(
        "app/ridl.toml",
        "[package]\nname = \"app\"\nversion = \"1.0.0\"\n",
    );
    let app = uri_of(&dir.write("app/lib.typl", APP));
    let (client, server) = start(uri_of(&dir.path().join("app")));

    did_open(&client, &app, APP);
    let shown = show_messages_before_answer(&client, 2);
    assert_eq!(shown.len(), 1, "one message: {shown:?}");
    let manifest = dir.path().join("ridl.toml").display().to_string();
    assert!(
        shown[0].message.contains(&format!("`{manifest}`")),
        "the message names the root manifest: {}",
        shown[0].message,
    );

    shut_down(&client, 3);
    server.join().expect("thread joins").expect("clean exit");
}

/// The editor is opened at a workspace member whose root `ridl.toml` has a
/// TOML syntax error: the load reads no package, so it is a load error. It is
/// shown once and names the root manifest.
#[test]
fn a_member_with_a_root_manifest_syntax_error_shows_one_error() {
    let dir = TempDir::new("member-syntax-root");
    dir.write("ridl.toml", "[workspace\nmembers = [\"app\"]\n");
    std::fs::create_dir_all(dir.path().join("app")).expect("create app");
    dir.write(
        "app/ridl.toml",
        "[package]\nname = \"app\"\nversion = \"1.0.0\"\n",
    );
    let app = uri_of(&dir.write("app/lib.typl", APP));
    let (client, server) = start(uri_of(&dir.path().join("app")));

    did_open(&client, &app, APP);
    let shown = show_messages_before_answer(&client, 2);
    assert_eq!(shown.len(), 1, "one message: {shown:?}");
    let manifest = dir.path().join("ridl.toml").display().to_string();
    assert!(
        shown[0].message.contains(&format!("`{manifest}`")),
        "the message names the root manifest: {}",
        shown[0].message,
    );

    shut_down(&client, 3);
    server.join().expect("thread joins").expect("clean exit");
}

/// The editor is opened at a directory whose `ridl.toml` cannot be read:
/// the initialize notice shows the error, and the first `didOpen` under the
/// same manifest does not show it again (issue #529, gap 2).
#[test]
fn the_initialize_notice_and_did_open_do_not_repeat_a_load_error() {
    let dir = TempDir::new("repeat-load-error");
    std::fs::create_dir_all(dir.path().join("project")).expect("create project");
    std::fs::write(dir.path().join("project/ridl.toml"), [0xff, 0xfe]).expect("write the manifest");
    let first = dir.write("project/first.typl", BROKEN);
    let (client, server) = start(uri_of(&dir.path().join("project")));

    did_open(&client, &uri_of(&first), BROKEN);
    let shown = show_messages_before_answer(&client, 2);
    assert_eq!(shown.len(), 1, "one message: {shown:?}");
    assert_eq!(shown[0].typ, lt::MessageType::WARNING);

    shut_down(&client, 3);
    server.join().expect("thread joins").expect("clean exit");
}

/// A file opened before its `ridl.toml` existed is a standalone overlay. When
/// a later `didOpen` loads the workspace that now contains it, its unsaved
/// buffer moves onto the loaded input: the file becomes a member of its
/// package, and the package sees the buffer, not the text on disk.
#[test]
fn an_overlay_inside_a_lazily_loaded_workspace_joins_it() {
    let dir = TempDir::new("lazy-migrate");
    std::fs::create_dir_all(dir.path().join("pkg")).expect("create pkg");
    let early = uri_of(&dir.write("pkg/early.typl", "package demo\n"));
    let (client, server) = start(uri_of(dir.path()));
    assert_eq!(next_show_message(&client).typ, lt::MessageType::WARNING);

    // The buffer declares `Early`, which the text on disk does not, and
    // carries the two findings of `BROKEN` on its line 2.
    did_open(
        &client,
        &early,
        "package demo\ntype Early: integer [0..10]\ntype Speed: integer [0..10ms]\n",
    );
    // Wait until the server has handled that `didOpen`, so the manifest
    // written next did not exist when it ran.
    assert_eq!(show_messages_before_answer(&client, 4), Vec::new());
    dir.write(
        "pkg/ridl.toml",
        "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n",
    );
    let later_text = "package demo\nstruct Holder { value: Early }\n";
    let later = uri_of(&dir.write("pkg/later.typl", later_text));
    did_open(&client, &later, later_text);
    let published = next_publish(&client, &early);
    assert_eq!(
        codes(&published.diagnostics),
        vec!["FORM-101", "TYPL-302"],
        "the buffer is analyzed once: no overlay is left beside the member",
    );

    // `Early` resolves from `later.typl` only if `early.typl` is a member of
    // package `demo` and that member carries the buffer text.
    let response = definition_at(&client, 2, later, pos(1, 24))
        .expect("Early resolves to the declaration in the buffer");
    let lt::GotoDefinitionResponse::Scalar(location) = response else {
        panic!("expected a single location, got {response:?}");
    };
    assert_eq!(location.uri.as_str(), early.as_str());
    assert_eq!(
        location.range,
        range((1, 5), (1, 10)),
        "the `Early` name span"
    );

    shut_down(&client, 3);
    server.join().expect("thread joins").expect("clean exit");
}

// ==========================================================================
// completion and rename
// ==========================================================================

/// Opens `text` as the buffer for `uri` (a workspace file or a standalone
/// overlay).
fn did_open(client: &Connection, uri: &lt::Uri, text: &str) {
    notify::<lt::notification::DidOpenTextDocument>(
        client,
        lt::DidOpenTextDocumentParams {
            text_document: lt::TextDocumentItem {
                uri: uri.clone(),
                language_id: "ridl".to_string(),
                version: 0,
                text: text.to_string(),
            },
        },
    );
}

/// Sends a completion request and returns the offered items.
fn complete_at(
    client: &Connection,
    id: i32,
    uri: lt::Uri,
    position: lt::Position,
) -> Vec<lt::CompletionItem> {
    request::<lt::request::Completion>(
        client,
        id,
        lt::CompletionParams {
            text_document_position: text_position(uri, position),
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
            context: None,
        },
    );
    let response = next_response(client);
    let parsed: Option<lt::CompletionResponse> =
        serde_json::from_value(response.response_result.expect("completion succeeds"))
            .expect("a valid completion result");
    match parsed {
        Some(lt::CompletionResponse::Array(items)) => items,
        Some(lt::CompletionResponse::List(list)) => list.items,
        None => Vec::new(),
    }
}

/// The labels of a set of completion items.
fn labels(items: &[lt::CompletionItem]) -> Vec<&str> {
    items.iter().map(|item| item.label.as_str()).collect()
}

/// The kind of the item labelled `label`, if present.
fn kind_of(items: &[lt::CompletionItem], label: &str) -> Option<lt::CompletionItemKind> {
    items
        .iter()
        .find(|item| item.label == label)
        .and_then(|item| item.kind)
}

/// Sends a rename request and returns the raw response (so a rejection can be
/// inspected as an error).
fn rename_raw(
    client: &Connection,
    id: i32,
    uri: lt::Uri,
    position: lt::Position,
    new_name: &str,
) -> Response {
    request::<lt::request::Rename>(
        client,
        id,
        lt::RenameParams {
            text_document_position: text_position(uri, position),
            new_name: new_name.to_string(),
            work_done_progress_params: Default::default(),
        },
    );
    next_response(client)
}

/// Sends a rename request that is expected to succeed and returns the edit.
fn rename_at(
    client: &Connection,
    id: i32,
    uri: lt::Uri,
    position: lt::Position,
    new_name: &str,
) -> lt::WorkspaceEdit {
    let response = rename_raw(client, id, uri, position, new_name);
    let parsed: Option<lt::WorkspaceEdit> =
        serde_json::from_value(response.response_result.expect("rename succeeds"))
            .expect("a valid rename result");
    parsed.expect("rename produces a workspace edit")
}

/// The text edits a workspace edit carries for `uri`, sorted by start position.
fn edits_for(edit: &lt::WorkspaceEdit, uri: &lt::Uri) -> Vec<lt::TextEdit> {
    // `WorkspaceEdit.changes` is keyed by `lsp_types::Uri`, whose inner cache
    // cell trips `mutable_key_type`; the key's identity never mutates.
    #[allow(clippy::mutable_key_type)]
    let changes = edit.changes.as_ref().expect("the edit carries changes");
    let mut edits = changes
        .iter()
        .find(|(key, _)| key.as_str() == uri.as_str())
        .map(|(_, edits)| edits.clone())
        .unwrap_or_default();
    edits.sort_by_key(|edit| (edit.range.start.line, edit.range.start.character));
    edits
}

/// Sends a prepareRename request and returns the parsed response.
fn prepare_rename_at(
    client: &Connection,
    id: i32,
    uri: lt::Uri,
    position: lt::Position,
) -> Option<lt::PrepareRenameResponse> {
    request::<lt::request::PrepareRenameRequest>(client, id, text_position(uri, position));
    let response = next_response(client);
    serde_json::from_value(response.response_result.expect("prepareRename succeeds"))
        .expect("a valid prepareRename result")
}

/// (a) Completion after `:` in a field type position offers the visible named
/// types (locals + `ridl.std`) and the primitives, each kind-annotated.
#[test]
fn completion_after_colon_offers_types_and_primitives() {
    let uri = path_to_uri("/ridl-lsp-complete/types.typl").expect("an absolute synthetic path");
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);

    // `struct Holder { item: }` on line 2; the colon is at column 20, so a
    // cursor at column 22 sits just past `: `.
    let text = "package demo\ntype Speed: integer [0..10]\nstruct Holder { item: }\n";
    did_open(&client, &uri, text);
    let items = complete_at(&client, 10, uri.clone(), pos(2, 22));
    let offered = labels(&items);

    assert!(
        offered.contains(&"Speed"),
        "local type offered: {offered:?}"
    );
    assert!(
        offered.contains(&"Timestamp"),
        "a ridl.std type offered: {offered:?}",
    );
    assert!(
        offered.contains(&"integer"),
        "a primitive offered: {offered:?}",
    );
    assert_eq!(
        kind_of(&items, "Speed"),
        Some(lt::CompletionItemKind::CLASS),
        "a named type is kind-annotated as a type",
    );
    assert_eq!(
        kind_of(&items, "integer"),
        Some(lt::CompletionItemKind::KEYWORD),
        "a primitive is kind-annotated as a keyword",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// A service is not a type, so a field type position does not offer one.
#[test]
fn completion_in_a_type_position_does_not_offer_a_service() {
    let uri =
        path_to_uri("/ridl-lsp-complete/no-service.ridl").expect("an absolute synthetic path");
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);

    // `struct Holder { item: }` on line 3; a cursor at column 22 sits just
    // past `: `.
    let text = "package demo\ninterface I {}\nservice Doors : I\nstruct Holder { item: }\n";
    did_open(&client, &uri, text);
    let items = complete_at(&client, 10, uri.clone(), pos(3, 22));
    let offered = labels(&items);

    assert!(
        offered.contains(&"integer"),
        "a primitive offered: {offered:?}"
    );
    assert!(
        !offered.contains(&"Doors"),
        "a service offered: {offered:?}"
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// (b) Completion after `import` offers the known package names, and after a
/// completed package path offers that package's public symbols.
#[test]
fn completion_after_import_offers_packages_and_symbols() {
    let dir = TempDir::new("complete-import");
    let (_veh, app) = write_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    // `import ` on line 1, cursor just past the keyword and its space.
    did_open(&client, &app, "package app\nimport \n");
    let packages = complete_at(&client, 10, app.clone(), pos(1, 7));
    let package_labels = labels(&packages);
    assert!(
        package_labels.contains(&"veh.common"),
        "a workspace package is offered: {package_labels:?}",
    );
    assert_eq!(
        kind_of(&packages, "veh.common"),
        Some(lt::CompletionItemKind::MODULE),
        "a package name is kind-annotated as a module",
    );

    // `import veh.common.` on line 1, cursor just past the final dot.
    did_open(&client, &app, "package app\nimport veh.common.\n");
    let symbols = complete_at(&client, 12, app.clone(), pos(1, 18));
    let symbol_labels = labels(&symbols);
    assert!(
        symbol_labels.contains(&"Speed"),
        "the package's public symbol is offered: {symbol_labels:?}",
    );

    shut_down(&client, 13);
    server.join().expect("thread joins").expect("clean exit");
}

/// (c) Completion at a definition-start position offers the definition
/// keywords and the modifiers.
#[test]
fn completion_at_definition_start_offers_keywords() {
    let uri = path_to_uri("/ridl-lsp-complete/keywords.typl").expect("an absolute synthetic path");
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);

    // A blank top-level line after the package declaration.
    let text = "package demo\n\n";
    did_open(&client, &uri, text);
    let items = complete_at(&client, 10, uri.clone(), pos(1, 0));
    let offered = labels(&items);

    for keyword in [
        "type", "const", "struct", "enum", "enumset", "union", "internal", "error",
    ] {
        assert!(
            offered.contains(&keyword),
            "definition keyword `{keyword}` offered: {offered:?}",
        );
    }
    assert_eq!(
        kind_of(&items, "struct"),
        Some(lt::CompletionItemKind::KEYWORD),
        "a definition keyword is kind-annotated as a keyword",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// (c') Completion inside a `matches` constraint offers the regex constants in
/// scope (a local one and a `ridl.std` pattern).
#[test]
fn completion_inside_match_offers_regex_consts() {
    let uri = path_to_uri("/ridl-lsp-complete/match.typl").expect("an absolute synthetic path");
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);

    did_open(&client, &uri, "package demo\n");
    for (index, keyword) in ["matches", "match"].into_iter().enumerate() {
        // The cursor sits just past the keyword and its space.
        let line = format!("type Code: string [1..8 {keyword} ");
        let text = format!(
            "package demo\nconst CODE_PATTERN = /[A-Z]+/\nconst MAX_SPEED: integer = 9\n{line}]\n"
        );
        client
            .sender
            .send(
                lsp_server::Notification::new(
                    "textDocument/didChange".to_string(),
                    serde_json::json!({
                        "textDocument": { "uri": uri.as_str(), "version": index + 2 },
                        "contentChanges": [{ "text": text }],
                    }),
                )
                .into(),
            )
            .expect("the server takes the change");
        let at = pos(3, line.len() as u32);
        let items = complete_at(&client, 10 + index as i32, uri.clone(), at);
        let offered = labels(&items);

        assert!(
            offered.contains(&"CODE_PATTERN"),
            "a local regex const offered after `{keyword}`: {offered:?}",
        );
        assert!(
            offered.contains(&"UUID_PATTERN"),
            "a ridl.std regex const offered after `{keyword}`: {offered:?}",
        );
        // A non-regex const is not offered as a pattern.
        assert!(
            !offered.contains(&"MAX_SPEED"),
            "only regex consts are offered after `{keyword}`: {offered:?}",
        );
    }

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Where a pattern clause can start in a `string` constraint, completion offers
/// `matches` and never the old word `match`.
#[test]
fn completion_offers_matches_where_a_pattern_clause_can_start() {
    let uri = path_to_uri("/ridl-lsp-complete/clause.ridl").expect("an absolute synthetic path");
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);
    did_open(&client, &uri, "package demo\n");

    for (index, (line, offered)) in [
        ("type A: string [|]", true),
        ("type A: string [1..8 |]", true),
        ("type A: string [1..8 ma|]", true),
        ("type A: string [1..8 match|]", true),
        ("type A: string [1..8 matches|]", true),
        ("type A: string [1..8 matches /a/ |]", true),
        ("type A: string [1..8 matches P |]", true),
        ("type A: string [1..8 |", true),
        ("struct S { a: string [8 |] }", true),
        ("type A: string [1..|]", false),
        ("type A: string [..100 |]", false),
        ("type A: string [..100 ma|]", false),
        ("type A: string [1..8 matches |]", false),
        ("type A: bytes [8 |]", false),
        ("type A: integer [0..8 |]", false),
        ("interface I { signal a: A [ | ] }", false),
        ("|", false),
    ]
    .into_iter()
    .enumerate()
    {
        let column = line.find('|').expect("a cursor") as u32;
        let text = format!("package demo\n{}\n", line.replace('|', ""));
        client
            .sender
            .send(
                lsp_server::Notification::new(
                    "textDocument/didChange".to_string(),
                    serde_json::json!({
                        "textDocument": { "uri": uri.as_str(), "version": index + 2 },
                        "contentChanges": [{ "text": text }],
                    }),
                )
                .into(),
            )
            .expect("the server takes the change");
        let items = complete_at(&client, 100 + index as i32, uri.clone(), pos(1, column));
        let labels = labels(&items);
        assert_eq!(labels.contains(&"matches"), offered, "{line}: {labels:?}");
        assert!(!labels.contains(&"match"), "{line}: {labels:?}");
        if offered {
            assert_eq!(
                kind_of(&items, "matches"),
                Some(lt::CompletionItemKind::KEYWORD),
                "{line}"
            );
        }
    }

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// (d) Renaming `Speed` across the two-package workspace also rewrites the
/// `import veh.common.Speed` line in `app` — the load-bearing case.
#[test]
fn rename_across_packages_updates_the_import_line() {
    let dir = TempDir::new("rename-import");
    let (veh, app) = write_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    // `type Speed` on line 2 of `veh-common/lib.typl`: the name spans 5..10.
    let edit = rename_at(&client, 10, veh.clone(), pos(2, 7), "Velocity");

    // The declaration and both struct references in veh.common are rewritten.
    let veh_edits = edits_for(&edit, &veh);
    assert_eq!(
        veh_edits.len(),
        3,
        "declaration + two references: {veh_edits:?}"
    );
    assert!(
        veh_edits.iter().all(|edit| edit.new_text == "Velocity"),
        "every veh edit inserts the new name: {veh_edits:?}",
    );
    assert_eq!(
        veh_edits[0].range,
        range((2, 5), (2, 10)),
        "the declaration"
    );

    // The import line AND the struct reference in app are rewritten.
    let app_edits = edits_for(&edit, &app);
    assert_eq!(
        app_edits.len(),
        2,
        "import line + one reference: {app_edits:?}"
    );
    assert!(
        app_edits.iter().all(|edit| edit.new_text == "Velocity"),
        "every app edit inserts the new name: {app_edits:?}",
    );
    // `import veh.common.Speed` on line 1: `Speed` spans columns 18..23.
    assert_eq!(
        app_edits[0].range,
        range((1, 18), (1, 23)),
        "the import line's imported-name segment is rewritten",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// (e) Rename invoked from the import line itself works: the cursor sits on the
/// imported name in `import veh.common.Speed`, where `symbol_at` finds nothing,
/// so the import-path entry point resolves the target.
#[test]
fn rename_from_the_import_line_works() {
    let dir = TempDir::new("rename-from-import");
    let (veh, app) = write_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    // `import veh.common.Speed` on line 1 of `app/lib.typl`: `Speed` is at 18.
    let edit = rename_at(&client, 10, app.clone(), pos(1, 20), "Velocity");

    let veh_edits = edits_for(&edit, &veh);
    assert_eq!(
        veh_edits.len(),
        3,
        "the declaration and its two references are found from the import: {veh_edits:?}",
    );
    let app_edits = edits_for(&edit, &app);
    assert_eq!(
        app_edits.len(),
        2,
        "the import and its reference: {app_edits:?}"
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// (f) Renaming a qualified reference `veh.common.Speed` rewrites only the
/// final `Speed` segment, never the whole qualified name.
#[test]
fn rename_of_a_qualified_reference_rewrites_only_the_last_segment() {
    let dir = TempDir::new("rename-qualified");
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"veh-common\", \"app\"]\n",
    );
    std::fs::create_dir_all(dir.path().join("veh-common")).expect("create veh-common");
    std::fs::create_dir_all(dir.path().join("app")).expect("create app");
    dir.write(
        "veh-common/ridl.toml",
        "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n",
    );
    let veh = dir.write(
        "veh-common/lib.typl",
        "package veh.common\ntype Speed: km/h\n",
    );
    dir.write(
        "app/ridl.toml",
        "[package]\nname = \"app\"\nversion = \"1.0.0\"\n",
    );
    // A qualified reference, no import statement.
    let app = dir.write(
        "app/lib.typl",
        "package app\nstruct Cabin { primary: veh.common.Speed }\n",
    );
    let veh_uri = uri_of(&veh);
    let app_uri = uri_of(&app);
    let (client, server) = start(uri_of(dir.path()));

    let edit = rename_at(&client, 10, veh_uri.clone(), pos(1, 7), "Velocity");

    let app_edits = edits_for(&edit, &app_uri);
    assert_eq!(app_edits.len(), 1, "one qualified reference: {app_edits:?}");
    let edited = &app_edits[0];
    assert_eq!(edited.new_text, "Velocity");
    assert_eq!(
        edited.range.end.character - edited.range.start.character,
        5,
        "only the 5-character `Speed` segment is edited, not the whole path",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// (g) Renaming into the reserved word `signal` is rejected.
#[test]
fn rename_into_a_reserved_word_is_rejected() {
    let dir = TempDir::new("rename-reserved");
    let (veh, _app) = write_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let response = rename_raw(&client, 10, veh.clone(), pos(2, 7), "signal");
    assert!(
        response.response_result.is_err(),
        "renaming to a reserved word fails: {response:?}",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// (h) Renaming `Speed` to `Cruise`, already declared in the same package, is
/// rejected as a collision.
#[test]
fn rename_introducing_a_duplicate_is_rejected() {
    let dir = TempDir::new("rename-dup");
    let (veh, _app) = write_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let response = rename_raw(&client, 10, veh.clone(), pos(2, 7), "Cruise");
    assert!(
        response.response_result.is_err(),
        "renaming onto an existing declaration fails: {response:?}",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Writes a three-member workspace with packages `a`, `b` and `c`, one
/// `lib.typl` each with the given text, and returns the three file URIs.
fn write_abc_workspace(dir: &TempDir, a: &str, b: &str, c: &str) -> (lt::Uri, lt::Uri, lt::Uri) {
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"a\", \"b\", \"c\"]\n",
    );
    let mut uris = Vec::new();
    for (name, text) in [("a", a), ("b", b), ("c", c)] {
        std::fs::create_dir_all(dir.path().join(name)).expect("create the member directory");
        dir.write(
            &format!("{name}/ridl.toml"),
            &format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\n"),
        );
        uris.push(uri_of(&dir.write(&format!("{name}/lib.typl"), text)));
    }
    let c_uri = uris.pop().expect("three URIs");
    let b_uri = uris.pop().expect("three URIs");
    let a_uri = uris.pop().expect("three URIs");
    (a_uri, b_uri, c_uri)
}

/// Asserts that a rename response is an error whose message reports that the
/// new name is already bound.
fn assert_rejected_as_already_bound(response: &Response) {
    match &response.response_result {
        Err(error) => assert!(
            error.message.contains("already names"),
            "the rejection reports the existing binding: {error:?}",
        ),
        Ok(value) => panic!("the rename was expected to be rejected, but it succeeded: {value}"),
    }
}

/// (issue #842) Renaming `a.Speed` to `Velocity` is rejected when package `a`
/// itself imports `b.Velocity`: the import already binds `Velocity` in the
/// declaring package, so the renamed declaration would collide with it.
#[test]
fn rename_onto_a_name_the_declaring_package_imports_is_rejected() {
    let dir = TempDir::new("rename-import-declaring");
    let (a, _b, _c) = write_abc_workspace(
        &dir,
        "package a\nimport b.Velocity\ntype Speed: km/h\nstruct Limits { cap: Velocity, measured: Speed }\n",
        "package b\ntype Velocity: km/h\n",
        "package c\n",
    );
    let (client, server) = start(uri_of(dir.path()));

    // `type Speed` on line 2: `Speed` spans 5..10.
    let response = rename_raw(&client, 10, a, pos(2, 7), "Velocity");
    assert_rejected_as_already_bound(&response);

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// (issue #842) Renaming `a.Speed` to `Velocity` is rejected when a third
/// package `c` imports both `a.Speed` and `b.Velocity`: the rewritten import
/// `a.Velocity` would bind the same local name as `b.Velocity`.
#[test]
fn rename_onto_a_name_an_importing_package_imports_is_rejected() {
    let dir = TempDir::new("rename-import-importing");
    let (a, _b, _c) = write_abc_workspace(
        &dir,
        "package a\ntype Speed: km/h\n",
        "package b\ntype Velocity: km/h\n",
        "package c\nimport a.Speed\nimport b.Velocity\nstruct Cabin { primary: Speed, secondary: Velocity }\n",
    );
    let (client, server) = start(uri_of(dir.path()));

    // `type Speed` on line 1: `Speed` spans 5..10.
    let response = rename_raw(&client, 10, a, pos(1, 7), "Velocity");
    assert_rejected_as_already_bound(&response);

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Guard for issue #842: when package `c` imports the target under an alias
/// (`import a.Speed as Pace`), the alias binds the local name, so renaming
/// `a.Speed` to `Velocity` does not collide with `c`'s `import b.Velocity`
/// and succeeds.
#[test]
fn rename_with_an_aliased_import_of_the_target_is_not_a_collision() {
    let dir = TempDir::new("rename-import-aliased");
    let (a, _b, c) = write_abc_workspace(
        &dir,
        "package a\ntype Speed: km/h\n",
        "package b\ntype Velocity: km/h\n",
        "package c\nimport a.Speed as Pace\nimport b.Velocity\nstruct Cabin { primary: Pace, secondary: Velocity }\n",
    );
    let (client, server) = start(uri_of(dir.path()));

    let edit = rename_at(&client, 10, a.clone(), pos(1, 7), "Velocity");

    let a_edits = edits_for(&edit, &a);
    assert_eq!(a_edits.len(), 1, "the declaration only: {a_edits:?}");
    // In c, only the imported-name segment of `import a.Speed as Pace` on
    // line 1 is rewritten: `Speed` spans 9..14.
    let c_edits = edits_for(&edit, &c);
    assert_eq!(c_edits.len(), 1, "only the import segment: {c_edits:?}");
    assert_eq!(
        c_edits[0].range,
        range((1, 9), (1, 14)),
        "the import segment"
    );
    assert_eq!(c_edits[0].new_text, "Velocity");

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// (i) Renaming a type to a name that violates the CamelCase convention (R7)
/// is rejected.
#[test]
fn rename_violating_the_case_convention_is_rejected() {
    let dir = TempDir::new("rename-case");
    let (veh, _app) = write_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    // A type must stay CamelCase; `velocity` is lowercase.
    let response = rename_raw(&client, 10, veh.clone(), pos(2, 7), "velocity");
    assert!(
        response.response_result.is_err(),
        "renaming a type to a lowercase name fails: {response:?}",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// prepareRename returns the name span on a renameable symbol and nothing on a
/// non-symbol position, so the client rejects an invalid rename early.
#[test]
fn prepare_rename_validates_the_cursor() {
    let dir = TempDir::new("prepare-rename");
    let (veh, _app) = write_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let on_name = prepare_rename_at(&client, 10, veh.clone(), pos(2, 7));
    match on_name {
        Some(lt::PrepareRenameResponse::Range(returned)) => {
            assert_eq!(returned, range((2, 5), (2, 10)), "the `Speed` name span");
        }
        other => panic!("expected a rename range, got {other:?}"),
    }

    // The `package` keyword is not a renameable symbol.
    let on_keyword = prepare_rename_at(&client, 11, veh.clone(), pos(0, 2));
    assert!(on_keyword.is_none(), "a keyword position is not renameable");

    shut_down(&client, 12);
    server.join().expect("thread joins").expect("clean exit");
}

/// (CRITICAL-1 regression) Renaming a symbol imported under an alias rewrites
/// the import line's imported-name segment but leaves the alias usage intact —
/// the alias binds the local name, so rewriting the usage would unbind it.
#[test]
fn rename_leaves_an_alias_usage_intact() {
    let dir = TempDir::new("rename-alias");
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"veh-common\", \"app\"]\n",
    );
    std::fs::create_dir_all(dir.path().join("veh-common")).expect("create veh-common");
    std::fs::create_dir_all(dir.path().join("app")).expect("create app");
    dir.write(
        "veh-common/ridl.toml",
        "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n",
    );
    let veh = dir.write(
        "veh-common/lib.typl",
        "package veh.common\ntype Speed: km/h\n",
    );
    dir.write(
        "app/ridl.toml",
        "[package]\nname = \"app\"\nversion = \"1.0.0\"\n",
    );
    // `Speed` is imported under the alias `Velocity`, then used as `Velocity`.
    let app = dir.write(
        "app/lib.typl",
        "package app\nimport veh.common.Speed as Velocity\nstruct Cabin { primary: Velocity }\n",
    );
    let veh_uri = uri_of(&veh);
    let app_uri = uri_of(&app);
    let (client, server) = start(uri_of(dir.path()));

    let edit = rename_at(&client, 10, veh_uri.clone(), pos(1, 7), "Rapidity");

    // The declaration in veh.common is rewritten.
    let veh_edits = edits_for(&edit, &veh_uri);
    assert_eq!(veh_edits.len(), 1, "the declaration only: {veh_edits:?}");
    assert_eq!(veh_edits[0].new_text, "Rapidity");

    // In app, ONLY the import line's imported-name segment is rewritten. The
    // `Velocity` usage on line 2 is left untouched — rewriting it would leave
    // `Rapidity` unbound.
    let app_edits = edits_for(&edit, &app_uri);
    assert_eq!(
        app_edits.len(),
        1,
        "only the import segment, not the alias usage: {app_edits:?}",
    );
    // `import veh.common.Speed as Velocity` on line 1: `Speed` spans 18..23.
    assert_eq!(
        app_edits[0].range,
        range((1, 18), (1, 23)),
        "the import segment"
    );
    assert_eq!(app_edits[0].new_text, "Rapidity");
    assert!(
        app_edits.iter().all(|edit| edit.range.start.line != 2),
        "no edit touches the `Velocity` usage on line 2: {app_edits:?}",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// (CRITICAL-2 regression) A `ridl.std` symbol is not renameable: prepareRename
/// returns null and rename fails, so no partial edit that drops the built-in
/// declaration while rewriting user references is ever produced.
#[test]
fn a_std_symbol_is_not_renameable() {
    let uri = path_to_uri("/ridl-lsp-std/std.typl").expect("an absolute synthetic path");
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);

    // A user struct referencing the built-in `ridl.std` type `Timestamp`.
    did_open(&client, &uri, "package demo\nstruct S { at: Timestamp }\n");

    // `Timestamp` on line 1 starts at column 15.
    let prepared = prepare_rename_at(&client, 10, uri.clone(), pos(1, 16));
    assert!(
        prepared.is_none(),
        "a ridl.std symbol cannot be renamed: {prepared:?}",
    );

    // Rename itself fails rather than emitting a partial edit.
    let response = rename_raw(&client, 11, uri.clone(), pos(1, 16), "Instant");
    assert!(
        response.response_result.is_err(),
        "renaming a std symbol fails: {response:?}",
    );

    shut_down(&client, 12);
    server.join().expect("thread joins").expect("clean exit");
}

// --- inlay hints -------------------------------------------------

/// Sends an inlay-hint range request and returns the parsed hints.
fn inlay_hints_at(
    client: &Connection,
    id: i32,
    uri: lt::Uri,
    range: lt::Range,
) -> Vec<lt::InlayHint> {
    request::<lt::request::InlayHintRequest>(
        client,
        id,
        lt::InlayHintParams {
            work_done_progress_params: Default::default(),
            text_document: lt::TextDocumentIdentifier { uri },
            range,
        },
    );
    let response = next_response(client);
    let parsed: Option<Vec<lt::InlayHint>> =
        serde_json::from_value(response.response_result.expect("inlay hints succeed"))
            .expect("a valid inlay-hint result");
    parsed.unwrap_or_default()
}

/// The string label of an inlay hint (every hint the server emits is a plain
/// string label).
fn label(hint: &lt::InlayHint) -> &str {
    match &hint.label {
        lt::InlayHintLabel::String(text) => text.as_str(),
        other => panic!("expected a string label, got {other:?}"),
    }
}

/// The `(position, label)` pairs of the hints of the given kind, in order.
fn hint_pairs(hints: &[lt::InlayHint], kind: lt::InlayHintKind) -> Vec<(lt::Position, String)> {
    hints
        .iter()
        .filter(|hint| hint.kind == Some(kind))
        .map(|hint| (hint.position, label(hint).to_string()))
        .collect()
}

/// A whole-file range: line 0 through a line past the end, which the server's
/// `LineIndex` clamps to the end of the text.
fn whole_file() -> lt::Range {
    range((0, 0), (1_000, 0))
}

/// The server advertises the inlay-hint capability, closing the LSP
/// feature set.
#[test]
fn advertises_the_inlay_hint_capability() {
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    let capabilities = initialize(&client, None);
    assert!(
        matches!(
            capabilities.inlay_hint_provider,
            Some(lt::OneOf::Left(true))
        ),
        "inlay hints advertised: {:?}",
        capabilities.inlay_hint_provider,
    );
    shut_down(&client, 1);
    server.join().expect("thread joins").expect("clean exit");
}

/// `initialize`'s result reports `serverInfo` with the given version when the
/// server is started through `run_with_version` — the entry point `ridl lsp`
/// uses to report its build version (docs/technotes/toolchain-distribution.md,
/// "How the binary learns its version"). The display version is retained
/// independently of the parsed release used by workspace pin checks.
#[test]
fn initialize_reports_the_server_version_when_given_one() {
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || {
        ridl_lsp::server::run_with_version(server_side, Some("editor-v1.2.3"))
    });

    request::<lt::request::Initialize>(&client, 1, lt::InitializeParams::default());
    notify::<lt::notification::Initialized>(&client, lt::InitializedParams {});
    let response = next_response(&client);
    let result: lt::InitializeResult =
        serde_json::from_value(response.response_result.expect("initialize succeeds"))
            .expect("a valid InitializeResult");
    let server_info = result.server_info.expect("serverInfo is present");
    assert_eq!(server_info.name, "ridl-lsp");
    assert_eq!(server_info.version.as_deref(), Some("editor-v1.2.3"));

    shut_down(&client, 2);
    server.join().expect("thread joins").expect("clean exit");
}

/// The version-less `run` reports `serverInfo` with a name and no `version`
/// field.
#[test]
fn initialize_omits_the_server_version_when_given_none() {
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));

    request::<lt::request::Initialize>(&client, 1, lt::InitializeParams::default());
    notify::<lt::notification::Initialized>(&client, lt::InitializedParams {});
    let response = next_response(&client);
    let result = response.response_result.expect("initialize succeeds");
    assert_eq!(result["serverInfo"]["name"], "ridl-lsp");
    assert!(
        result["serverInfo"].get("version").is_none(),
        "no version field: {result}"
    );

    shut_down(&client, 2);
    server.join().expect("thread joins").expect("clean exit");
}

/// The §7.4 tombstone struct: the two live fields render their derived
/// ordinals, and the reserved slot between them is counted, so `speed` is `#3`,
/// not `#2` — a reorder is visibly a renumbering (general form §6.3).
#[test]
fn inlay_hints_render_struct_field_ordinals_counting_the_tombstone() {
    let uri = path_to_uri("/ridl-lsp-inlay-struct/solo.typl").expect("an absolute synthetic path");
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);

    // `struct DriverProfile { name / reserved legacyChecksum / speed }` — the
    // §7.4 example. `Name` and `Speed` are primitive-backed, so no unit hints.
    did_open(
        &client,
        &uri,
        "package demo\n\
         type Name: string [1..64]\n\
         type Speed: integer [0..250]\n\
         struct DriverProfile {\n\
        \x20 name: Name\n\
        \x20 reserved legacyChecksum\n\
        \x20 speed: Speed\n\
         }\n",
    );

    let hints = inlay_hints_at(&client, 10, uri.clone(), whole_file());
    // `name` on line 4 (cols 2..6) is #1; `speed` on line 6 (cols 2..7) is #3 —
    // the tombstone on line 5 occupies slot 2.
    assert_eq!(
        hint_pairs(&hints, lt::InlayHintKind::PARAMETER),
        vec![(pos(4, 6), "#1".to_string()), (pos(6, 7), "#3".to_string()),],
        "field ordinals count the reserved tombstone",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// A unit-typed `type` renders the unit's human reading after the UCUM code,
/// from `UcumExpr::display_name` over the canonical unit the checker stored.
#[test]
fn inlay_hint_expands_a_unit_typed_declaration() {
    let uri = path_to_uri("/ridl-lsp-inlay-unit/solo.typl").expect("an absolute synthetic path");
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);

    did_open(
        &client,
        &uri,
        "package demo\ntype Speed: km/h [0.0..250.0 step 0.5]\n",
    );

    let hints = inlay_hints_at(&client, 10, uri.clone(), whole_file());
    // `km/h` on line 1 spans cols 12..16; the reading is anchored after it.
    assert_eq!(
        hint_pairs(&hints, lt::InlayHintKind::TYPE),
        vec![(pos(1, 16), "\u{27e8}kilometer per hour\u{27e9}".to_string())],
        "the unit expansion reads the canonical UCUM unit",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// An enum's values render the number that is their wire identity — the
/// explicit integer value, read from the IR, not a positional ordinal. `PARK`
/// is the first value yet renders `#0`, because its transport identity is `0`.
#[test]
fn inlay_hints_render_enum_value_wire_numbers() {
    let uri = path_to_uri("/ridl-lsp-inlay-enum/solo.typl").expect("an absolute synthetic path");
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);

    did_open(
        &client,
        &uri,
        "package demo\n\
         enum GearPosition {\n\
        \x20 PARK = 0\n\
        \x20 DRIVE = 1\n\
        \x20 REVERSE = 2\n\
         }\n",
    );

    let hints = inlay_hints_at(&client, 10, uri.clone(), whole_file());
    assert_eq!(
        hint_pairs(&hints, lt::InlayHintKind::PARAMETER),
        vec![
            (pos(2, 6), "#0".to_string()), // PARK, cols 2..6
            (pos(3, 7), "#1".to_string()), // DRIVE, cols 2..7
            (pos(4, 9), "#2".to_string()), // REVERSE, cols 2..9
        ],
        "enum values render their wire value, not a declaration-order position",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// A union's arms render their declaration-order ordinal. The request is a
/// range request scoped to the union body, so the fields of the two structs on
/// earlier lines fall outside the window and are excluded.
#[test]
fn inlay_hint_renders_union_arm_ordinals_within_the_requested_range() {
    let uri = path_to_uri("/ridl-lsp-inlay-union/solo.typl").expect("an absolute synthetic path");
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);

    did_open(
        &client,
        &uri,
        "package demo\n\
         struct Reading { value: integer [0..100] }\n\
         struct Fault { code: integer [0..255] }\n\
         union SensorResult {\n\
        \x20 ok: Reading\n\
        \x20 err: Fault\n\
         }\n",
    );

    // Lines 4..5 are the union arms; the struct fields sit on lines 1..2, out
    // of the requested window.
    let hints = inlay_hints_at(&client, 10, uri.clone(), range((4, 0), (6, 0)));
    assert_eq!(
        hint_pairs(&hints, lt::InlayHintKind::PARAMETER),
        vec![
            (pos(4, 4), "#1".to_string()), // `ok`, cols 2..4
            (pos(5, 5), "#2".to_string()), // `err`, cols 2..5
        ],
        "only the in-range union arm ordinals are returned",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

// --- the ridl interaction layer ---------------------------------

/// The typl vocabulary the ridl fixture contract imports.
const RIDL_VOCAB: &str = "package veh.common\n\
/// Vehicle speed over ground\n\
type Speed: km/h [0.0..250.0 step 0.5]\n\
type Version: string [0..32]\n";

/// The ridl fixture contract: one interface holding all five interaction
/// kinds plus a `reserved` tombstone at ordinal 6, a named-shape service, and
/// an inline-shape service.
///
/// `engineTemp`'s payload sits behind a block comment holding a two-byte `°`,
/// so its UTF-16 column and its byte offset differ — the fixture that pins the
/// `convert` bridge on the ridl side.
const RIDL_CONTRACT: &str = "package veh.cluster\n\
\n\
import veh.common.Speed\n\
import veh.common.Version\n\
\n\
struct DoorPayload {\n\
\x20 sensorId : integer [0..15]\n\
\x20 isOpen   : boolean\n\
}\n\
\n\
struct CalReport {\n\
\x20 offset : integer [0..100]\n\
}\n\
\n\
error enum CalError {\n\
\x20 SENSOR_UNAVAILABLE = 0\n\
}\n\
\n\
/// Main vehicle status contract shape.\n\
interface VehicleStatus {\n\
\x20 /// Current vehicle speed\n\
\x20 signal currentSpeed : Speed @10ms\n\
\x20 signal cabinLoad : Speed\n\
\x20 signal engineTemp : /* \u{b0}C */ Speed @[20ms..100ms]\n\
\x20 event doorOpened : DoorPayload @[50ms..500ms]\n\
\x20 command setGear(position: Speed) @[20ms..200ms]\n\
\x20 reserved resetCounters\n\
\x20 query calibrate(axle: Speed): CalReport | CalError @[..100ms]\n\
\x20 fixed softwareVersion : Version\n\
}\n\
\n\
service Cruise : VehicleStatus\n\
\n\
service Cabin {\n\
\x20 signal temperature : Speed @[1s..10s]\n\
\x20 command setTarget(t: Speed)\n\
}\n";

/// Writes the two-member ridl fixture workspace to `dir` and returns the
/// `(vocabulary, contract)` file URIs.
fn write_ridl_workspace(dir: &TempDir) -> (lt::Uri, lt::Uri) {
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"veh-common\", \"cluster\"]\n",
    );
    std::fs::create_dir_all(dir.path().join("veh-common")).expect("create veh-common");
    std::fs::create_dir_all(dir.path().join("cluster")).expect("create cluster");
    dir.write(
        "veh-common/ridl.toml",
        "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n",
    );
    let vocab = dir.write("veh-common/lib.typl", RIDL_VOCAB);
    dir.write(
        "cluster/ridl.toml",
        "[package]\nname = \"veh.cluster\"\nversion = \"1.0.0\"\n",
    );
    let contract = dir.write("cluster/contract.ridl", RIDL_CONTRACT);
    (uri_of(&vocab), uri_of(&contract))
}

/// The UTF-16 LSP position of the start of the `occurrence`-th (0-based)
/// match of `needle` in `text`. Keeps the ridl tests readable without hand
/// counting columns; the UTF-16 test below pins one column literally as well,
/// so the helper itself cannot mask a conversion bug.
fn find_pos(text: &str, needle: &str, occurrence: usize) -> lt::Position {
    let byte = text
        .match_indices(needle)
        .nth(occurrence)
        .unwrap_or_else(|| panic!("`{needle}` occurs at least {} times", occurrence + 1))
        .0;
    let line = text[..byte].matches('\n').count() as u32;
    let line_start = text[..byte].rfind('\n').map_or(0, |index| index + 1);
    let character = text[line_start..byte].encode_utf16().count() as u32;
    lt::Position { line, character }
}

/// The hover markdown at `position`, or a panic naming what was missing.
fn hover_markdown(client: &Connection, id: i32, uri: lt::Uri, position: lt::Position) -> String {
    let hover = hover_at(client, id, uri, position).expect("the position has hover content");
    match hover.contents {
        lt::HoverContents::Markup(markup) => markup.value,
        other => panic!("expected markdown hover, got {other:?}"),
    }
}

/// Hover on a signal renders its kind, resolved payload, ordinal, and the
/// resolved strict-periodic timing with the per-kind reading general form
/// §6.2 derives for a state interaction.
#[test]
fn hover_on_a_signal_shows_kind_payload_ordinal_and_the_signal_reading() {
    let dir = TempDir::new("ridl-hover-signal");
    let (_vocab, contract) = write_ridl_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let value = hover_markdown(
        &client,
        10,
        contract,
        find_pos(RIDL_CONTRACT, "currentSpeed", 0),
    );
    assert!(value.contains("signal"), "kind: {value}");
    assert!(value.contains("veh.common.Speed"), "payload: {value}");
    assert!(value.contains("km/h"), "payload unit: {value}");
    assert!(
        value.contains("[0..250 step 0.5]"),
        "payload range: {value}"
    );
    assert!(value.contains("#1"), "ordinal: {value}");
    assert!(value.contains("strict periodic"), "timing mode: {value}");
    assert!(value.contains("10ms"), "timing bound: {value}");
    assert!(
        value.contains("min = rate floor (debounce), max = staleness bound (refresh ceiling)"),
        "the general form §6.2 signal reading: {value}",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on an event renders the occurrence reading — throttle and TTL —
/// which general form §6.2 derives from the declaring keyword, not from the
/// annotation.
#[test]
fn hover_on_an_event_shows_the_throttle_and_ttl_reading() {
    let dir = TempDir::new("ridl-hover-event");
    let (_vocab, contract) = write_ridl_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let value = hover_markdown(
        &client,
        10,
        contract,
        find_pos(RIDL_CONTRACT, "doorOpened", 0),
    );
    assert!(value.contains("event"), "kind: {value}");
    assert!(value.contains("DoorPayload"), "payload: {value}");
    assert!(value.contains("#4"), "ordinal: {value}");
    assert!(value.contains("[50ms..500ms]"), "timing bounds: {value}");
    assert!(
        value.contains(
            "min = rate floor (throttle), max = staleness bound \
             (TTL: stale occurrences discarded)"
        ),
        "the general form §6.2 event reading: {value}",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// An untimed signal is not untimed in the IR: the configured default is
/// resolved at compile time, and hover says so (ridl §9.1).
#[test]
fn hover_on_an_untimed_signal_shows_the_applied_default() {
    let dir = TempDir::new("ridl-hover-default");
    let (_vocab, contract) = write_ridl_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let value = hover_markdown(
        &client,
        10,
        contract,
        find_pos(RIDL_CONTRACT, "cabinLoad", 0),
    );
    assert!(value.contains("#2"), "ordinal: {value}");
    assert!(
        value.contains("default [100ms..1000ms] applied"),
        "the applied default: {value}",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on a command renders its kind, ordinal, and resolved parameters.
#[test]
fn hover_on_a_command_shows_its_ordinal_and_parameters() {
    let dir = TempDir::new("ridl-hover-command");
    let (_vocab, contract) = write_ridl_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let value = hover_markdown(&client, 10, contract, find_pos(RIDL_CONTRACT, "setGear", 0));
    assert!(value.contains("command"), "kind: {value}");
    assert!(
        value.contains("position: veh.common.Speed"),
        "parameter: {value}",
    );
    assert!(value.contains("#5"), "ordinal: {value}");

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on a bounded command renders the declared bounds in the signature and
/// the RPC reading ridl §9.3 derives: the call throttle, and a response bound
/// on acceptance — the §6.1 acknowledgment, not execution (ADR-0015
/// decision 3).
#[test]
fn hover_on_a_bounded_command_shows_the_throttle_and_acceptance_reading() {
    let dir = TempDir::new("ridl-hover-command-bounds");
    let (_vocab, contract) = write_ridl_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let value = hover_markdown(&client, 10, contract, find_pos(RIDL_CONTRACT, "setGear", 0));
    assert!(
        value.contains("@[20ms..200ms]"),
        "signature suffix: {value}"
    );
    assert!(value.contains("range `[20ms..200ms]`"), "bounds: {value}");
    assert!(
        value.contains(
            "min = call throttle (the caller must not call faster), \
             max = response bound (acceptance: the §6.1 acknowledgment, not execution)"
        ),
        "the ridl §9.3 command reading: {value}",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on a bounded query renders the same call-throttle reading with the
/// response bound on the reply, over the half-open `@[..max]` spelling.
#[test]
fn hover_on_a_bounded_query_shows_the_reply_reading() {
    let dir = TempDir::new("ridl-hover-query-bounds");
    let (_vocab, contract) = write_ridl_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let value = hover_markdown(
        &client,
        10,
        contract,
        find_pos(RIDL_CONTRACT, "calibrate", 0),
    );
    assert!(value.contains("@[..100ms]"), "signature suffix: {value}");
    assert!(value.contains("range `[..100ms]`"), "bounds: {value}");
    assert!(
        value.contains(
            "min = call throttle (the caller must not call faster), \
             max = response bound (the reply)"
        ),
        "the ridl §9.3 query reading: {value}",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// An RPC with no declared bound resolves the built-in command default
/// `[..1s]` (ridl §9.3), so the hover renders that bound and says it is the
/// default.
#[test]
fn hover_on_an_rpc_with_no_declared_bound_renders_the_default_bound() {
    let dir = TempDir::new("ridl-hover-rpc-unbounded");
    let (_vocab, contract) = write_ridl_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let value = hover_markdown(
        &client,
        10,
        contract,
        find_pos(RIDL_CONTRACT, "setTarget", 0),
    );
    assert!(value.contains("command"), "kind: {value}");
    assert!(
        value.contains("@[..1s]"),
        "the default signature suffix: {value}"
    );
    assert!(
        value.contains("**Timing:** range `[..1s]` (default [..1s] applied)"),
        "the default Timing line: {value}",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on a `fixed` renders its kind, payload, and ordinal — the tombstone
/// before it is counted, so it is `#8`, not `#7`.
#[test]
fn hover_on_a_fixed_shows_its_payload_and_tombstone_counted_ordinal() {
    let dir = TempDir::new("ridl-hover-fixed");
    let (_vocab, contract) = write_ridl_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let value = hover_markdown(
        &client,
        10,
        contract,
        find_pos(RIDL_CONTRACT, "softwareVersion", 0),
    );
    assert!(value.contains("fixed"), "kind: {value}");
    assert!(value.contains("veh.common.Version"), "payload: {value}");
    assert!(
        value.contains("#8"),
        "the tombstone-counted ordinal: {value}"
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on a fallible query names both arms and closes with the general form
/// §6.4 wording — Stratum 3 is detected, not undefined.
#[test]
fn hover_on_a_fallible_query_names_both_arms_and_the_stratum_three_wording() {
    let dir = TempDir::new("ridl-hover-query");
    let (_vocab, contract) = write_ridl_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let value = hover_markdown(
        &client,
        10,
        contract,
        find_pos(RIDL_CONTRACT, "calibrate", 0),
    );
    assert!(value.contains("query"), "kind: {value}");
    assert!(value.contains("#7"), "ordinal: {value}");
    assert!(value.contains("CalReport"), "the ok arm: {value}");
    assert!(value.contains("CalError"), "the error arm: {value}");
    assert!(
        value.contains("infrastructure failure — detected, undeclared"),
        "the verbatim general form §6.4 sentence: {value}",
    );
    assert!(
        !value.contains("undefined behavior") && !value.contains("undefined behaviour"),
        "Stratum 3 is never described as undefined behavior: {value}",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on the `|` of an inline fallible return renders the same two-arm
/// reading and the same §6.4 wording as the query hover.
#[test]
fn hover_on_the_fallible_pipe_shows_both_arms_and_the_strata_note() {
    let dir = TempDir::new("ridl-hover-pipe");
    let (_vocab, contract) = write_ridl_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let value = hover_markdown(
        &client,
        10,
        contract,
        find_pos(RIDL_CONTRACT, "| CalError", 0),
    );
    assert!(value.contains("CalReport"), "the ok arm: {value}");
    assert!(value.contains("CalError"), "the error arm: {value}");
    assert!(
        value.contains("infrastructure failure — detected, undeclared"),
        "the verbatim general form §6.4 sentence: {value}",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on a service names its interface shape and states the ridl §14.5
/// posture neutrality — a service says nothing about its wire realization.
#[test]
fn hover_on_a_service_shows_its_interface_and_the_posture_note() {
    let dir = TempDir::new("ridl-hover-service");
    let (_vocab, contract) = write_ridl_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let value = hover_markdown(
        &client,
        10,
        contract.clone(),
        pos_in(RIDL_CONTRACT, "service Cruise", 0, 8),
    );
    assert!(value.contains("service"), "kind: {value}");
    assert!(
        value.contains("veh.cluster.Cruise"),
        "service name: {value}"
    );
    assert!(value.contains("VehicleStatus"), "interface shape: {value}");
    assert!(
        value.contains("deriving the posture per deployment is reserved (rsdl §12)"),
        "the posture note: {value}"
    );

    // The inline-shape form reports its own member count instead of a name.
    let inline = hover_markdown(
        &client,
        12,
        contract,
        pos_in(RIDL_CONTRACT, "service Cabin", 0, 8),
    );
    assert!(inline.contains("inline"), "inline shape: {inline}");
    assert!(
        inline.contains("deriving the posture per deployment is reserved (rsdl §12)"),
        "the posture note: {inline}"
    );

    shut_down(&client, 13);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on an interaction inside a service's *inline* shape works, and names
/// the interaction under the service's global name.
///
/// The shape holding it is not in `Package.interfaces` — it lives inside
/// `Service.shape` — so the lookup behind this hover walks `Package::shapes()`.
/// Without that, hover over half the interaction surface of a contract would
/// return nothing at all.
#[test]
fn hover_on_an_interaction_inside_an_inline_service_shape_names_the_service() {
    let dir = TempDir::new("ridl-hover-inline-member");
    let (_vocab, contract) = write_ridl_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let signal = hover_markdown(
        &client,
        10,
        contract.clone(),
        find_pos(RIDL_CONTRACT, "temperature", 0),
    );
    assert!(
        signal.contains("signal veh.cluster.Cabin.temperature"),
        "the owner is the service's global name, not the empty inline shape \
         name: {signal}",
    );
    assert!(
        signal.contains("#1"),
        "the inline shape's own ordinal: {signal}"
    );

    // The second member proves the ordinal sequence is the inline shape's, not
    // a continuation of the named interface's.
    let command = hover_markdown(
        &client,
        12,
        contract,
        find_pos(RIDL_CONTRACT, "setTarget", 0),
    );
    assert!(
        command.contains("command veh.cluster.Cabin.setTarget"),
        "the owner: {command}",
    );
    assert!(command.contains("#2"), "ordinal: {command}");

    shut_down(&client, 13);
    server.join().expect("thread joins").expect("clean exit");
}

/// Ordinal inlay hints number every interaction of an interface body and the
/// `reserved` tombstone among them — the editor half of the general form §6.3
/// mitigation.
#[test]
fn inlay_hints_number_every_interaction_and_the_reserved_tombstone() {
    let dir = TempDir::new("ridl-inlay-interface");
    let (_vocab, contract) = write_ridl_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let hints = inlay_hints_at(&client, 10, contract, whole_file());
    let ordinals = hint_pairs(&hints, lt::InlayHintKind::PARAMETER);
    let labels: Vec<&str> = ordinals
        .iter()
        .map(|(_, label)| label.as_str())
        .filter(|label| label.starts_with('#'))
        .collect();
    // The struct and enum bodies contribute their own numbers first; the eight
    // interface slots follow in declaration order, tombstone included.
    assert!(
        labels
            .windows(8)
            .any(|window| window == ["#1", "#2", "#3", "#4", "#5", "#6", "#7", "#8"]),
        "eight contiguous interface ordinals: {labels:?}",
    );

    let at = |needle: &str| {
        let start = find_pos(RIDL_CONTRACT, needle, 0);
        pos(
            start.line,
            start.character + needle.encode_utf16().count() as u32,
        )
    };
    for (needle, expected) in [
        ("currentSpeed", "#1"),
        ("cabinLoad", "#2"),
        ("engineTemp", "#3"),
        ("doorOpened", "#4"),
        ("setGear", "#5"),
        ("resetCounters", "#6"),
        ("calibrate", "#7"),
        ("softwareVersion", "#8"),
    ] {
        assert!(
            ordinals.contains(&(at(needle), expected.to_string())),
            "`{needle}` carries {expected}: {ordinals:?}",
        );
    }

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// A service's inline shape carries its own ordinal sequence, and the inlay
/// hints render it — an inline shape is an interface body in every way that
/// matters to wire identity.
#[test]
fn inlay_hints_number_a_service_inline_shape() {
    let dir = TempDir::new("ridl-inlay-service");
    let (_vocab, contract) = write_ridl_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let hints = inlay_hints_at(&client, 10, contract, whole_file());
    let ordinals = hint_pairs(&hints, lt::InlayHintKind::PARAMETER);
    let at = |needle: &str| {
        let start = find_pos(RIDL_CONTRACT, needle, 0);
        pos(
            start.line,
            start.character + needle.encode_utf16().count() as u32,
        )
    };
    assert!(
        ordinals.contains(&(at("temperature"), "#1".to_string())),
        "the inline shape's first member: {ordinals:?}",
    );
    assert!(
        ordinals.contains(&(at("setTarget"), "#2".to_string())),
        "the inline shape's second member: {ordinals:?}",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Goto-definition on an interaction's payload reference crosses the package
/// boundary to the typl declaration.
#[test]
fn goto_definition_on_an_interaction_payload_crosses_packages() {
    let dir = TempDir::new("ridl-goto-payload");
    let (vocab, contract) = write_ridl_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    // The `Speed` payload of `signal currentSpeed`.
    let position = find_pos(RIDL_CONTRACT, "currentSpeed : Speed", 0);
    let position = pos(position.line, position.character + 16);
    let response = definition_at(&client, 10, contract, position).expect("the payload resolves");
    let location = match response {
        lt::GotoDefinitionResponse::Scalar(location) => location,
        other => panic!("expected a single location, got {other:?}"),
    };
    assert_eq!(
        location.uri.as_str(),
        vocab.as_str(),
        "declared in veh.common"
    );
    assert_eq!(
        location.range,
        range((2, 5), (2, 10)),
        "the `Speed` name span",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Goto-definition on a service's interface reference jumps to the interface
/// declaration, and find-references from the interface finds that reference.
#[test]
fn goto_definition_and_references_work_on_a_service_interface_reference() {
    let dir = TempDir::new("ridl-goto-service");
    let (_vocab, contract) = write_ridl_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let reference = find_pos(RIDL_CONTRACT, "VehicleStatus", 1);
    let declaration = find_pos(RIDL_CONTRACT, "VehicleStatus", 0);
    let response = definition_at(
        &client,
        10,
        contract.clone(),
        pos(reference.line, reference.character + 2),
    )
    .expect("the interface reference resolves");
    let location = match response {
        lt::GotoDefinitionResponse::Scalar(location) => location,
        other => panic!("expected a single location, got {other:?}"),
    };
    assert_eq!(location.uri.as_str(), contract.as_str());
    assert_eq!(
        location.range,
        range(
            (declaration.line, declaration.character),
            (declaration.line, declaration.character + 13),
        ),
        "the `VehicleStatus` name span",
    );

    let locations = references_at(
        &client,
        12,
        contract.clone(),
        pos(declaration.line, declaration.character + 2),
        false,
    )
    .expect("the interface is a symbol");
    assert_eq!(
        locations.len(),
        1,
        "the service's shape reference, got: {locations:?}",
    );
    assert_eq!(
        locations[0].range.start, reference,
        "the reference inside the service declaration",
    );

    shut_down(&client, 13);
    server.join().expect("thread joins").expect("clean exit");
}

/// A contract composing two interfaces into one service (ADR-0015 decision
/// 12).
const RIDL_COMPOSED: &str = "package veh.body\n\
\n\
type Flag : boolean\n\
\n\
interface DoorControl {\n\
\x20 signal locked : Flag @[1s..10s]\n\
}\n\
\n\
interface HealthBlock {\n\
\x20 signal alive : Flag @[1s..10s]\n\
}\n\
\n\
service Doors : DoorControl, HealthBlock\n";

/// Writes the composed-service fixture as a one-member workspace.
fn write_composed_workspace(dir: &TempDir) -> lt::Uri {
    dir.write(
        "ridl.toml",
        "[package]\nname = \"veh.body\"\nversion = \"1.0.0\"\n",
    );
    uri_of(&dir.write("doors.ridl", RIDL_COMPOSED))
}

/// Hover on a composed service renders the whole list — both interface
/// references, in source order — and goto-definition on each reference jumps
/// to its own interface declaration: the LSP follows the list, not one
/// reference.
#[test]
fn hover_and_goto_follow_a_composed_services_shape_list() {
    let dir = TempDir::new("ridl-composed-service");
    let contract = write_composed_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let value = hover_markdown(
        &client,
        10,
        contract.clone(),
        pos_in(RIDL_COMPOSED, "service Doors", 0, 8),
    );
    assert!(
        value.contains("DoorControl"),
        "the first reference: {value}"
    );
    assert!(
        value.contains("HealthBlock"),
        "the second reference: {value}"
    );
    assert!(
        value.contains("deriving the posture per deployment is reserved (rsdl §12)"),
        "the §14.5 note: {value}"
    );

    // Goto-definition on the SECOND interface reference: a walk that stopped
    // at the first `PathType` child would land on `DoorControl`.
    let reference = find_pos(RIDL_COMPOSED, "HealthBlock", 1);
    let declaration = find_pos(RIDL_COMPOSED, "HealthBlock", 0);
    let response = definition_at(
        &client,
        12,
        contract.clone(),
        pos(reference.line, reference.character + 2),
    )
    .expect("the second shape reference resolves");
    let location = match response {
        lt::GotoDefinitionResponse::Scalar(location) => location,
        other => panic!("expected a single location, got {other:?}"),
    };
    assert_eq!(location.uri.as_str(), contract.as_str());
    assert_eq!(
        location.range,
        range(
            (declaration.line, declaration.character),
            (declaration.line, declaration.character + 11),
        ),
        "the `HealthBlock` declaration's name span",
    );

    shut_down(&client, 13);
    server.join().expect("thread joins").expect("clean exit");
}

/// Completion after a `:` in payload position offers the visible named types,
/// and completion at an interaction-start position offers the five kind
/// keywords plus `reserved`.
#[test]
fn completion_inside_an_interface_body_covers_both_contexts() {
    let dir = TempDir::new("ridl-completion");
    let (_vocab, contract) = write_ridl_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    // Just after the `: ` of `signal currentSpeed : Speed`.
    let payload = find_pos(RIDL_CONTRACT, "currentSpeed : Speed", 0);
    let items = complete_at(
        &client,
        10,
        contract.clone(),
        pos(payload.line, payload.character + 15),
    );
    let types = labels(&items);
    assert!(types.contains(&"Speed"), "named types: {types:?}");
    assert!(
        types.contains(&"DoorPayload"),
        "local named types: {types:?}",
    );

    // The start of the `reserved resetCounters` line — an interaction-start
    // position inside the interface body.
    let start = find_pos(RIDL_CONTRACT, "reserved resetCounters", 0);
    let items = complete_at(&client, 12, contract, pos(start.line, start.character));
    let keywords = labels(&items);
    for keyword in ["signal", "event", "command", "query", "fixed", "reserved"] {
        assert!(
            keywords.contains(&keyword),
            "`{keyword}` offered at an interaction start: {keywords:?}",
        );
    }

    shut_down(&client, 13);
    server.join().expect("thread joins").expect("clean exit");
}

/// A payload reference preceded on its own line by a two-byte `°` resolves at
/// its UTF-16 column, not its byte offset — the `convert` bridge is the only
/// place positions cross, on the ridl side too.
#[test]
fn hover_on_a_payload_after_a_multibyte_comment_uses_utf16_columns() {
    let dir = TempDir::new("ridl-utf16");
    let (_vocab, contract) = write_ridl_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    // `  signal engineTemp : /* °C */ Speed @[20ms..100ms]` — `Speed` starts
    // at UTF-16 column 31 but byte offset 32 within the line.
    let payload = find_pos(RIDL_CONTRACT, "*/ Speed", 0);
    let payload = pos(payload.line, payload.character + 3);
    assert_eq!(payload.character, 31, "the UTF-16 column of `Speed`");

    let hover = hover_at(
        &client,
        10,
        contract,
        pos(payload.line, payload.character + 2),
    )
    .expect("the payload reference has hover content");
    let value = match hover.contents {
        lt::HoverContents::Markup(markup) => markup.value,
        other => panic!("expected markdown hover, got {other:?}"),
    };
    assert!(
        value.contains("veh.common.Speed"),
        "resolved payload: {value}"
    );
    assert_eq!(
        hover.range.expect("hover reports its range").start,
        payload,
        "the reference span starts at the UTF-16 column",
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

// --- the rsdl system layer ----------------------------------------

/// The contracts the rsdl fixture's system is built from: two interfaces, a
/// named-shape service for each, and an inline-shape service.
const RSDL_CONTRACTS: &str = "package veh.adas\n\
\n\
type Flag: boolean\n\
\n\
interface CruiseControl {\n\
\x20 signal engaged: Flag @[100ms..1s]\n\
}\n\
\n\
interface LaneAssist {\n\
\x20 signal active: Flag @[100ms..1s]\n\
}\n\
\n\
service Pacing : CruiseControl\n\
\n\
service Keeping : LaneAssist\n\
\n\
service Access {\n\
\x20 signal alive: Flag @[1s..10s]\n\
}\n";

/// The rsdl fixture: each reference form of rsdl reference §4 in a slot that
/// admits it — a component in a system and a distribution, an instance, a bare
/// and a qualified interface, an inline-shape service after `requires`, a lone
/// service, and a `for` reference. It checks with one warning, RSDL-804 on
/// `linux.cpuset`.
const RSDL_SYSTEM: &str = "package veh.topology\n\
\n\
import veh.adas.LaneAssist\n\
\n\
/// A component.\n\
component Cruise [ instances = (primary, backup) ] {\n\
\x20 offers veh.adas.Pacing\n\
\x20 requires LaneAssist\n\
}\n\
\n\
/// A component.\n\
component Lane { offers veh.adas.Keeping }\n\
\n\
/// A component.\n\
component Panel { requires veh.adas.LaneAssist, requires veh.adas.Access }\n\
\n\
/// The system.\n\
system Vehicle { Cruise, Lane, Panel, veh.adas.Access }\n\
\n\
/// The distribution.\n\
distribution Adas { veh.adas.Access, Cruise, Lane, Panel }\n\
\n\
/// The deployment.\n\
deployment Production for Vehicle {\n\
\x20 /// A machine.\n\
\x20 machine Hpc { Cruise.primary, Lane, veh.adas.Access }\n\
\x20 /// A machine.\n\
\x20 machine Cockpit { Cruise.backup, Panel [ linux.cpuset = (2, 3) ] }\n\
}\n";

/// Writes the rsdl fixture as a two-member workspace and returns the
/// `(contracts, system)` file URIs.
fn write_rsdl_workspace(dir: &TempDir) -> (lt::Uri, lt::Uri) {
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"adas\", \"topology\"]\n",
    );
    for (member, package) in [("adas", "veh.adas"), ("topology", "veh.topology")] {
        std::fs::create_dir_all(dir.path().join(member)).expect("create the member directory");
        dir.write(
            &format!("{member}/ridl.toml"),
            &format!("[package]\nname = \"{package}\"\nversion = \"1.0.0\"\n"),
        );
    }
    let contracts = dir.write("adas/adas.ridl", RSDL_CONTRACTS);
    let system = dir.write("topology/system.rsdl", RSDL_SYSTEM);
    (uri_of(&contracts), uri_of(&system))
}

/// The range of the `occurrence`-th match of `needle` in `text`, on one line.
fn range_of(text: &str, needle: &str, occurrence: usize) -> lt::Range {
    let start = find_pos(text, needle, occurrence);
    let length = needle.encode_utf16().count() as u32;
    range(
        (start.line, start.character),
        (start.line, start.character + length),
    )
}

/// The position `offset` UTF-16 units into the `occurrence`-th match of
/// `needle` in `text`.
fn pos_in(text: &str, needle: &str, occurrence: usize, offset: u32) -> lt::Position {
    let start = find_pos(text, needle, occurrence);
    pos(start.line, start.character + offset)
}

/// An `.rsdl` file publishes what the rsdl system query raises, and the
/// RSDL-804 warning `ridl check` shows for a backend key no backend claims:
/// from the loaded workspace, then from an edited buffer.
#[test]
fn an_rsdl_file_publishes_the_system_checks_and_rsdl_804() {
    let dir = TempDir::new("rsdl-diagnostics");
    let (_contracts, system) = write_rsdl_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let initial = next_publish(&client, &system);
    assert_eq!(codes(&initial.diagnostics), vec!["RSDL-804"]);
    assert_eq!(
        initial.diagnostics[0].range,
        range_of(RSDL_SYSTEM, "linux.cpuset = (2, 3)", 0),
        "the warning spans the whole backend key",
    );
    assert_eq!(
        initial.diagnostics[0].severity,
        Some(lt::DiagnosticSeverity::WARNING)
    );

    // A system member line naming nothing is RSDL-602 (rsdl reference §3.1),
    // which only the system query raises.
    let edited = RSDL_SYSTEM.replace(
        "Panel, veh.adas.Access }",
        "Panel, veh.adas.Access, Missing }",
    );
    did_open(&client, &system, &edited);
    let opened = next_publish(&client, &system);
    assert_eq!(codes(&opened.diagnostics), vec!["RSDL-602", "RSDL-804"]);
    assert_eq!(opened.diagnostics[0].range, range_of(&edited, "Missing", 0));
    assert_eq!(
        opened.diagnostics[0].severity,
        Some(lt::DiagnosticSeverity::ERROR)
    );

    shut_down(&client, 2);
    server.join().expect("thread joins").expect("clean exit");
}

/// Go-to-definition follows each rsdl reference form (rsdl reference §4) to
/// the declaration the checker binds it to: in the `.rsdl` file for a
/// component, an instance and the system, in the ridl contract for a service
/// and an interface.
#[test]
fn goto_definition_follows_each_rsdl_reference_form() {
    let dir = TempDir::new("rsdl-goto");
    let (contracts, system) = write_rsdl_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    // (what the cursor is on, cursor, file and range of the declaration).
    let cases = [
        (
            "a component in a system member line",
            pos_in(RSDL_SYSTEM, "{ Cruise, Lane", 0, 3),
            &system,
            range_of(RSDL_SYSTEM, "Cruise", 0),
        ),
        (
            "a component in a distribution member line",
            pos_in(RSDL_SYSTEM, "Access, Cruise", 0, 9),
            &system,
            range_of(RSDL_SYSTEM, "Cruise", 0),
        ),
        (
            "the instance segment of a placement line",
            pos_in(RSDL_SYSTEM, "Cruise.primary", 0, 9),
            &system,
            range_of(RSDL_SYSTEM, "primary", 0),
        ),
        (
            "the component segment of a placement line",
            pos_in(RSDL_SYSTEM, "Cruise.backup", 0, 2),
            &system,
            range_of(RSDL_SYSTEM, "Cruise", 0),
        ),
        (
            "the `for` reference",
            pos_in(RSDL_SYSTEM, "for Vehicle", 0, 5),
            &system,
            range_of(RSDL_SYSTEM, "Vehicle", 0),
        ),
        (
            "a service on an `offers` line",
            pos_in(RSDL_SYSTEM, "offers veh.adas.Pacing", 0, 12),
            &contracts,
            range_of(RSDL_CONTRACTS, "Pacing", 0),
        ),
        (
            "a bare interface on a `requires` line",
            pos_in(RSDL_SYSTEM, "requires LaneAssist", 0, 10),
            &contracts,
            range_of(RSDL_CONTRACTS, "LaneAssist", 0),
        ),
        (
            "a qualified interface on a `requires` line",
            pos_in(RSDL_SYSTEM, "requires veh.adas.LaneAssist", 0, 20),
            &contracts,
            range_of(RSDL_CONTRACTS, "LaneAssist", 0),
        ),
        (
            "an inline-shape service on a `requires` line",
            pos_in(RSDL_SYSTEM, "requires veh.adas.Access", 0, 12),
            &contracts,
            range_of(RSDL_CONTRACTS, "Access", 0),
        ),
        (
            "a lone service in a placement line",
            pos_in(RSDL_SYSTEM, "Lane, veh.adas.Access }", 0, 8),
            &contracts,
            range_of(RSDL_CONTRACTS, "Access", 0),
        ),
    ];
    for (id, (what, cursor, uri, declaration)) in (10..).zip(cases) {
        let response = definition_at(&client, id, system.clone(), cursor)
            .unwrap_or_else(|| panic!("{what} resolves"));
        let location = match response {
            lt::GotoDefinitionResponse::Scalar(location) => location,
            other => panic!("{what}: expected a single location, got {other:?}"),
        };
        assert_eq!(location.uri.as_str(), uri.as_str(), "{what}: the file");
        assert_eq!(location.range, declaration, "{what}: the declared name");
    }

    shut_down(&client, 30);
    server.join().expect("thread joins").expect("clean exit");
}

/// A reference the checker binds to nothing has no definition, even when its
/// text names a declaration: an instance in a system member line is RSDL-602
/// (rsdl reference §3.1), and a service that a declared component offers,
/// written as a member line, is RSDL-504 (§6).
#[test]
fn goto_definition_follows_no_rsdl_reference_the_checker_rejects() {
    let dir = TempDir::new("rsdl-goto-rejected");
    let (_contracts, system) = write_rsdl_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let edited = RSDL_SYSTEM.replace(
        "system Vehicle { Cruise, Lane, Panel, veh.adas.Access }",
        "system Vehicle { Cruise.primary, Lane, Panel, veh.adas.Access, veh.adas.Pacing }",
    );
    did_open(&client, &system, &edited);
    let cases = [
        (
            "an instance in a system member line",
            pos_in(&edited, "{ Cruise.primary", 0, 10),
        ),
        (
            "a service its component offers, in a system member line",
            pos_in(&edited, "Access, veh.adas.Pacing", 0, 12),
        ),
    ];
    for (id, (what, cursor)) in (10..).zip(cases) {
        let response = definition_at(&client, id, system.clone(), cursor);
        assert!(response.is_none(), "{what}: got {response:?}");
    }

    shut_down(&client, 12);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on an rsdl reference renders what it names: a component with its
/// instances and lines, an instance, the system, a ridl interface, and a ridl
/// service with its posture note.
#[test]
fn hover_on_an_rsdl_reference_renders_the_named_declaration() {
    let dir = TempDir::new("rsdl-hover");
    let (_contracts, system) = write_rsdl_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));
    let hover = |id: i32, needle: &str, offset: u32| {
        let cursor = pos_in(RSDL_SYSTEM, needle, 0, offset);
        hover_markdown(&client, id, system.clone(), cursor)
    };
    // (request id, cursor needle and offset, what the markdown holds).
    let cases: [(i32, &str, u32, &[&str]); 6] = [
        (
            10,
            "{ Cruise, Lane",
            3,
            &[
                "component veh.topology.Cruise",
                "**Instances:** `primary`, `backup`",
                "**Offers:** `veh.adas.Pacing`",
                "**Requires:** `LaneAssist`",
            ],
        ),
        (
            11,
            "Lane, Panel",
            1,
            &["**Instances:** the unit instance `Unit`"],
        ),
        (
            12,
            "for Vehicle",
            5,
            &[
                "system veh.topology.Vehicle",
                "**Members:** `Cruise`, `Lane`, `Panel`, `veh.adas.Access`",
            ],
        ),
        (
            13,
            "requires veh.adas.LaneAssist",
            20,
            &["interface veh.adas.LaneAssist"],
        ),
        (
            14,
            "requires veh.adas.Access",
            12,
            &["service veh.adas.Access { … }", "**Shape:** inline"],
        ),
        (
            15,
            "offers veh.adas.Pacing",
            12,
            &[
                "service veh.adas.Pacing : CruiseControl",
                "deriving the posture per deployment is reserved (rsdl §12)",
            ],
        ),
    ];
    for (id, needle, offset, parts) in cases {
        let markdown = hover(id, needle, offset);
        for part in parts {
            assert!(
                markdown.contains(part),
                "`{part}` at `{needle}`:\n{markdown}"
            );
        }
    }

    // An instance hover covers the instance segment only.
    let cursor = pos_in(RSDL_SYSTEM, "Cruise.primary", 0, 9);
    let instance = hover_at(&client, 16, system.clone(), cursor).expect("an instance hovers");
    let lt::HoverContents::Markup(markup) = instance.contents else {
        panic!("expected markdown hover");
    };
    assert!(
        markup.value.contains("veh.topology.Cruise.primary"),
        "{}",
        markup.value
    );
    assert_eq!(instance.range, Some(range_of(RSDL_SYSTEM, "primary", 1)));

    shut_down(&client, 17);
    server.join().expect("thread joins").expect("clean exit");
}

/// The locations of a references result, sorted by file, then position, so a
/// comparison does not depend on the order the server walks the model in.
fn sorted_locations(locations: Vec<lt::Location>) -> Vec<(String, lt::Range)> {
    let mut sorted: Vec<(String, lt::Range)> = locations
        .into_iter()
        .map(|location| (location.uri.as_str().to_string(), location.range))
        .collect();
    sorted.sort_by_key(|(uri, range)| (uri.clone(), range.start.line, range.start.character));
    sorted
}

/// Find-references in an `.rsdl` file follows the rsdl references the checker
/// binds: a component from a reference to it and from its own name, an
/// instance, a service in each slot that names it, and an interface.
#[test]
fn find_references_follows_rsdl_references() {
    let dir = TempDir::new("rsdl-references");
    let (contracts, system) = write_rsdl_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));
    let at = |uri: &lt::Uri, text: &str, needle: &str, occurrence: usize| {
        (uri.as_str().to_string(), range_of(text, needle, occurrence))
    };

    // Every `Cruise` of the fixture: the declaration, the system and
    // distribution member lines, and the component segment of both placement
    // lines.
    let cruise: Vec<_> = (0..5)
        .map(|occurrence| at(&system, RSDL_SYSTEM, "Cruise", occurrence))
        .collect();
    // `primary`: the declared instance and the placement line naming it.
    let primary = vec![
        at(&system, RSDL_SYSTEM, "primary", 0),
        at(&system, RSDL_SYSTEM, "primary", 1),
    ];
    // `veh.adas.Access`: the declaration in the contracts, then the
    // `requires` line of `Panel` and the three member lines.
    let mut access = vec![at(&contracts, RSDL_CONTRACTS, "Access", 0)];
    access.extend((0..4).map(|occurrence| at(&system, RSDL_SYSTEM, "veh.adas.Access", occurrence)));
    // `LaneAssist`: the declaration and the service of the contracts, and
    // both `requires` lines, a qualified one whole, as the ridl navigation
    // reports a qualified reference.
    let lane_assist = vec![
        at(&contracts, RSDL_CONTRACTS, "LaneAssist", 0),
        at(&contracts, RSDL_CONTRACTS, "LaneAssist", 1),
        at(&system, RSDL_SYSTEM, "LaneAssist", 1),
        at(&system, RSDL_SYSTEM, "veh.adas.LaneAssist", 1),
    ];

    // (what the cursor is on, cursor, the expected locations).
    let cases = [
        (
            "a component in a system member line",
            pos_in(RSDL_SYSTEM, "{ Cruise, Lane", 0, 3),
            cruise.clone(),
        ),
        (
            "the component segment of a placement line",
            pos_in(RSDL_SYSTEM, "Cruise.backup", 0, 2),
            cruise.clone(),
        ),
        (
            "the name of a component declaration",
            pos_in(RSDL_SYSTEM, "component Cruise", 0, 11),
            cruise,
        ),
        (
            "the instance segment of a placement line",
            pos_in(RSDL_SYSTEM, "Cruise.primary", 0, 9),
            primary.clone(),
        ),
        (
            "a declared instance",
            pos_in(RSDL_SYSTEM, "(primary", 0, 2),
            primary,
        ),
        (
            "a lone service in a placement line",
            pos_in(RSDL_SYSTEM, "Lane, veh.adas.Access }", 0, 8),
            access,
        ),
        (
            "a qualified interface on a `requires` line",
            pos_in(RSDL_SYSTEM, "requires veh.adas.LaneAssist", 0, 20),
            lane_assist,
        ),
    ];
    for (id, (what, cursor, mut expected)) in (10..).zip(cases) {
        let locations = references_at(&client, id, system.clone(), cursor, true)
            .unwrap_or_else(|| panic!("{what}: a references result"));
        expected.sort_by_key(|(uri, range)| (uri.clone(), range.start.line, range.start.character));
        assert_eq!(sorted_locations(locations), expected, "{what}");
    }

    // Without the declaration, a component's references are its four
    // reference sites.
    let locations = references_at(
        &client,
        20,
        system.clone(),
        pos_in(RSDL_SYSTEM, "{ Cruise, Lane", 0, 3),
        false,
    )
    .expect("a references result");
    let expected: Vec<_> = (1..5)
        .map(|occurrence| at(&system, RSDL_SYSTEM, "Cruise", occurrence))
        .collect();
    assert_eq!(sorted_locations(locations), expected);

    // From the name of the system declaration: the declaration and the `for`
    // reference.
    let locations = references_at(
        &client,
        21,
        system.clone(),
        pos_in(RSDL_SYSTEM, "system Vehicle", 0, 9),
        true,
    )
    .expect("a references result");
    assert_eq!(
        sorted_locations(locations),
        vec![
            at(&system, RSDL_SYSTEM, "Vehicle", 0),
            at(&system, RSDL_SYSTEM, "Vehicle", 1),
        ],
    );

    // A distribution, a deployment and a machine are named by no reference.
    let names = [
        (
            "distribution",
            pos_in(RSDL_SYSTEM, "distribution Adas", 0, 14),
        ),
        (
            "deployment",
            pos_in(RSDL_SYSTEM, "deployment Production", 0, 12),
        ),
        ("machine", pos_in(RSDL_SYSTEM, "machine Hpc", 0, 9)),
    ];
    for (id, (what, cursor)) in (22..).zip(names) {
        let locations = references_at(&client, id, system.clone(), cursor, true);
        assert!(
            locations.as_ref().is_none_or(Vec::is_empty),
            "{what}: {locations:?}"
        );
    }

    shut_down(&client, 30);
    server.join().expect("thread joins").expect("clean exit");
}

/// The rsdl completion fixture: the bodies hold an empty line or a trailing
/// comma where a line is being written.
const RSDL_COMPLETION: &str = "package veh.topology\n\
\n\
import veh.adas.LaneAssist\n\
import veh.adas.Flag\n\
\n\
component Cruise [ instances = (primary, backup) ] {\n\
\x20 offers veh.adas.Pacing\n\
\x20 requires LaneAssist\n\
\x20 \n\
}\n\
\n\
component Lane { offers veh.adas.Keeping }\n\
\n\
system Vehicle { Cruise, Lane, veh.adas.Access,  }\n\
\n\
deployment Production for Vehicle {\n\
\x20 machine Hpc { Cruise.primary, Lane, veh.adas.Access,  }\n\
\x20 \n\
}\n\
\n";

/// Completion in an `.rsdl` file offers what the slot under the cursor
/// admits (rsdl reference §3, §4): the rsdl declaration keywords at the top
/// level, the component line keywords in a component body, services after
/// `offers`, interfaces and inline-shape services after `requires`, components
/// and the services no component offers on a member line, instances too on a
/// placement line, systems after `for`,
/// and `machine` in a deployment body. No typl keyword is offered.
#[test]
fn completion_in_an_rsdl_file_offers_what_the_slot_admits() {
    let dir = TempDir::new("rsdl-completion");
    let (_contracts, system) = write_rsdl_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));
    did_open(&client, &system, RSDL_COMPLETION);
    let text = RSDL_COMPLETION;
    let services = ["veh.adas.Access", "veh.adas.Pacing", "veh.adas.Keeping"];

    // (what the cursor is on, cursor, offered labels, labels not offered).
    let cases: [(&str, lt::Position, Vec<&str>, Vec<&str>); 8] = [
        (
            "the top level",
            pos(19, 0),
            vec!["component", "deployment", "distribution", "system"],
            vec!["type", "struct", "interface"],
        ),
        (
            "an empty line of a component body",
            pos(8, 2),
            vec!["offers", "requires"],
            vec!["type", "Cruise"],
        ),
        (
            "after `offers`",
            pos_after(text, "{ offers ", 0),
            services.to_vec(),
            vec!["Cruise", "LaneAssist", "offers"],
        ),
        (
            "after `requires`",
            pos_after(text, "requires ", 0),
            vec!["LaneAssist", "veh.adas.Access"],
            vec![
                "Cruise",
                "requires",
                "veh.adas.Pacing",
                "veh.adas.Keeping",
                "Flag",
                "CruiseControl",
            ],
        ),
        (
            "a system member line",
            pos_after(text, "veh.adas.Access, ", 0),
            vec!["Cruise", "Lane", "veh.adas.Access"],
            vec!["Cruise.primary", "Vehicle", "veh.adas.Keeping", "type"],
        ),
        (
            "a placement line",
            pos_after(text, "veh.adas.Access, ", 1),
            vec![
                "Cruise",
                "Cruise.primary",
                "Cruise.backup",
                "Lane",
                "veh.adas.Access",
            ],
            vec!["Vehicle", "type"],
        ),
        (
            "after `for`",
            pos_after(text, "for ", 0),
            vec!["Vehicle"],
            vec!["Cruise", "veh.adas.Access"],
        ),
        (
            "an empty line of a deployment body",
            pos(17, 2),
            vec!["machine"],
            vec!["Cruise", "type"],
        ),
    ];
    for (id, (what, cursor, offered, absent)) in (10..).zip(cases) {
        let items = complete_at(&client, id, system.clone(), cursor);
        let got = labels(&items);
        for label in offered {
            assert!(got.contains(&label), "{what}: `{label}` in {got:?}");
        }
        for label in absent {
            assert!(!got.contains(&label), "{what}: no `{label}` in {got:?}");
        }
    }

    // A partly written dotted reference is replaced whole: the item's edit
    // starts where the reference does.
    let partial = text.replace(
        "veh.adas.Access,  }\n\x20 \n",
        "veh.adas.Access, veh.adas.a }\n\x20 \n",
    );
    did_open(&client, &system, &partial);
    let cursor = pos_after(&partial, "veh.adas.a ", 0);
    let cursor = pos(cursor.line, cursor.character - 1);
    let items = complete_at(&client, 30, system.clone(), cursor);
    let item = items
        .iter()
        .find(|item| item.label == "veh.adas.Access")
        .unwrap_or_else(|| panic!("the service is offered: {:?}", labels(&items)));
    let Some(lt::CompletionTextEdit::Edit(edit)) = &item.text_edit else {
        panic!("the item carries a text edit: {item:?}");
    };
    let start = range_of(&partial, "veh.adas.a ", 0).start;
    assert_eq!(edit.range, lt::Range::new(start, cursor));
    assert_eq!(edit.new_text, "veh.adas.Access");

    shut_down(&client, 31);
    server.join().expect("thread joins").expect("clean exit");
}

/// Completion in an `.rsdl` file never rewrites the keyword the cursor sits
/// right after, and a partly written qualified reference to a declaration of
/// the file's own package matches that declaration and keeps its qualifier.
#[test]
fn rsdl_completion_keeps_the_keyword_and_the_qualifier() {
    let dir = TempDir::new("rsdl-completion-edits");
    let (_contracts, system) = write_rsdl_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    // A partly written reference after `offers`, `requires` or `for` is
    // completed and replaced from its start.
    let partials = [
        (
            "{ offers veh.adas.Keeping }",
            "{ offers veh.ad }",
            "veh.ad",
            "veh.adas.Keeping",
        ),
        (
            "requires LaneAssist",
            "requires LaneA",
            "LaneA",
            "LaneAssist",
        ),
        ("for Vehicle", "for Veh", "Veh", "Vehicle"),
    ];
    for (id, (from, to, written, label)) in (10..).zip(partials) {
        let text = RSDL_COMPLETION.replace(from, to);
        did_open(&client, &system, &text);
        let index = to.find(written).expect("the written part is in the line");
        let start = pos_in(&text, to, 0, index as u32);
        let cursor = pos(start.line, start.character + written.len() as u32);
        let items = complete_at(&client, id, system.clone(), cursor);
        let item = items
            .iter()
            .find(|item| item.label == label)
            .unwrap_or_else(|| panic!("`{to}`: `{label}` in {:?}", labels(&items)));
        let Some(lt::CompletionTextEdit::Edit(edit)) = &item.text_edit else {
            panic!("`{to}`: the item carries a text edit: {item:?}");
        };
        assert_eq!(edit.range, lt::Range::new(start, cursor), "`{to}`");
    }

    // `veh.topology.Cr` on a placement line: the own-package component is
    // offered, matched by its qualified name, and written qualified.
    let text = RSDL_COMPLETION.replace(
        "veh.adas.Access,  }\n\x20 \n",
        "veh.adas.Access, veh.topology.Cr }\n\x20 \n",
    );
    did_open(&client, &system, &text);
    let start = find_pos(&text, "veh.topology.Cr", 0);
    let cursor = pos_after(&text, "veh.topology.Cr", 0);
    let items = complete_at(&client, 20, system.clone(), cursor);
    let item = items
        .iter()
        .find(|item| item.label == "Cruise")
        .unwrap_or_else(|| panic!("the component is offered: {:?}", labels(&items)));
    assert_eq!(item.filter_text.as_deref(), Some("veh.topology.Cruise"));
    let Some(lt::CompletionTextEdit::Edit(edit)) = &item.text_edit else {
        panic!("the item carries a text edit: {item:?}");
    };
    assert_eq!(edit.range, lt::Range::new(start, cursor));
    assert_eq!(edit.new_text, "veh.topology.Cruise");

    // A bare reference with a dot, `Cruise.pr`, stays bare: the instance is
    // matched and written by its label.
    let text = RSDL_COMPLETION.replace(
        "veh.adas.Access,  }\n\x20 \n",
        "veh.adas.Access, Cruise.pr }\n\x20 \n",
    );
    did_open(&client, &system, &text);
    let start = find_pos(&text, "Cruise.pr", 0);
    let cursor = pos_after(&text, "Cruise.pr", 0);
    let items = complete_at(&client, 22, system.clone(), cursor);
    let item = items
        .iter()
        .find(|item| item.label == "Cruise.primary")
        .unwrap_or_else(|| panic!("the instance is offered: {:?}", labels(&items)));
    assert_eq!(item.filter_text, None, "{item:?}");
    let Some(lt::CompletionTextEdit::Edit(edit)) = &item.text_edit else {
        panic!("the item carries a text edit: {item:?}");
    };
    assert_eq!(edit.range, lt::Range::new(start, cursor));
    assert_eq!(edit.new_text, "Cruise.primary");

    // A keyword written as a segment after a dot is part of the reference:
    // `veh.offers.Cr` and `veh.offers` are replaced from `veh`, and
    // `string.Cr`, whose first segment is a keyword, from `string`.
    for (id, written) in (23..).zip(["veh.offers.Cr", "veh.offers", "string.Cr"]) {
        let text = RSDL_COMPLETION.replace(
            "veh.adas.Access,  }\n\x20 \n",
            &format!("veh.adas.Access, {written} }}\n\x20 \n"),
        );
        did_open(&client, &system, &text);
        let needle = format!("{written} }}");
        let start = find_pos(&text, &needle, 0);
        let cursor = pos(start.line, start.character + written.len() as u32);
        let items = complete_at(&client, id, system.clone(), cursor);
        let item = items
            .iter()
            .find(|item| item.label == "Cruise")
            .unwrap_or_else(|| panic!("`{written}`: the component is offered"));
        let Some(lt::CompletionTextEdit::Edit(edit)) = &item.text_edit else {
            panic!("`{written}`: the item carries a text edit: {item:?}");
        };
        assert_eq!(edit.range, lt::Range::new(start, cursor), "`{written}`");
    }

    shut_down(&client, 30);
    server.join().expect("thread joins").expect("clean exit");
}

/// prepareRename in an `.rsdl` file answers the name segment of a component,
/// an instance, a system or a service under the cursor.
#[test]
fn prepare_rename_in_an_rsdl_file_answers_the_rsdl_name() {
    let dir = TempDir::new("rsdl-prepare-rename");
    let (_contracts, system) = write_rsdl_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    // (what the cursor is on, cursor, the name span, or none).
    let cases = [
        (
            "a component in a system member line",
            pos_in(RSDL_SYSTEM, "{ Cruise, Lane", 0, 3),
            Some(range_of(RSDL_SYSTEM, "Cruise", 1)),
        ),
        (
            "the component segment of a placement line",
            pos_in(RSDL_SYSTEM, "Cruise.backup", 0, 2),
            Some(range_of(RSDL_SYSTEM, "Cruise", 4)),
        ),
        (
            "the instance segment of a placement line",
            pos_in(RSDL_SYSTEM, "Cruise.primary", 0, 9),
            Some(range_of(RSDL_SYSTEM, "primary", 1)),
        ),
        (
            "the `for` reference",
            pos_in(RSDL_SYSTEM, "for Vehicle", 0, 5),
            Some(range_of(RSDL_SYSTEM, "Vehicle", 1)),
        ),
        (
            "the name of a component declaration",
            pos_in(RSDL_SYSTEM, "component Lane", 0, 11),
            Some(lt::Range::new(
                pos_in(RSDL_SYSTEM, "component Lane", 0, 10),
                pos_in(RSDL_SYSTEM, "component Lane", 0, 14),
            )),
        ),
        (
            "a service on an `offers` line",
            pos_in(RSDL_SYSTEM, "offers veh.adas.Pacing", 0, 12),
            Some(range_of(RSDL_SYSTEM, "Pacing", 0)),
        ),
    ];
    for (id, (what, cursor, expected)) in (10..).zip(cases) {
        let response = prepare_rename_at(&client, id, system.clone(), cursor);
        let range = response.map(|response| match response {
            lt::PrepareRenameResponse::Range(range) => range,
            other => panic!("{what}: expected a range, got {other:?}"),
        });
        assert_eq!(range, expected, "{what}");
    }

    shut_down(&client, 20);
    server.join().expect("thread joins").expect("clean exit");
}

/// Rename in an `.rsdl` file rewrites an rsdl declaration's name and the name
/// segment of every reference the checker binds to it, and the import lines
/// that bind it. A new name that breaks the case convention, that is
/// reserved, or that a declaration of the package already holds is refused.
#[test]
fn rename_in_an_rsdl_file_rewrites_the_rsdl_references() {
    let dir = TempDir::new("rsdl-rename");
    let (_contracts, system) = write_rsdl_workspace(&dir);
    // A third member imports the component and names it in a distribution.
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"adas\", \"topology\", \"extra\"]\n",
    );
    std::fs::create_dir_all(dir.path().join("extra")).expect("create the member directory");
    dir.write(
        "extra/ridl.toml",
        "[package]\nname = \"veh.extra\"\nversion = \"1.0.0\"\n",
    );
    let extra_text = "package veh.extra\n\
\n\
import veh.topology.Cruise\n\
\n\
/// The distribution.\n\
distribution Spare { Cruise, veh.topology.Lane }\n";
    let extra = uri_of(&dir.write("extra/extra.rsdl", extra_text));
    let (client, server) = start(uri_of(dir.path()));

    let ranges = |edit: &lt::WorkspaceEdit, uri: &lt::Uri| -> Vec<lt::Range> {
        edits_for(edit, uri)
            .into_iter()
            .map(|edit| edit.range)
            .collect()
    };

    // A component, from a reference: its declaration and every reference.
    let edit = rename_at(
        &client,
        10,
        system.clone(),
        pos_in(RSDL_SYSTEM, "{ Cruise, Lane", 0, 3),
        "Cruiser",
    );
    let expected: Vec<lt::Range> = (0..5)
        .map(|occurrence| range_of(RSDL_SYSTEM, "Cruise", occurrence))
        .collect();
    assert_eq!(
        ranges(&edit, &system),
        expected,
        "the component in its file"
    );
    assert_eq!(
        ranges(&edit, &extra),
        vec![
            range_of(extra_text, "Cruise", 0),
            range_of(extra_text, "Cruise", 1)
        ],
        "the import line and the member line of the importing package"
    );
    assert!(
        edits_for(&edit, &system)
            .iter()
            .all(|edit| edit.new_text == "Cruiser")
    );

    // A component named by a qualified reference: only its last segment.
    let edit = rename_at(
        &client,
        11,
        system.clone(),
        pos_in(RSDL_SYSTEM, "component Lane", 0, 11),
        "Lanes",
    );
    assert_eq!(
        ranges(&edit, &extra),
        vec![range_of(extra_text, "Lane", 0)],
        "the last segment of `veh.topology.Lane`"
    );

    // An instance: its declaration and the placement line.
    let edit = rename_at(
        &client,
        12,
        system.clone(),
        pos_in(RSDL_SYSTEM, "Cruise.primary", 0, 9),
        "main",
    );
    assert_eq!(
        ranges(&edit, &system),
        vec![
            range_of(RSDL_SYSTEM, "primary", 0),
            range_of(RSDL_SYSTEM, "primary", 1),
        ],
    );

    // Refusals: (what, cursor, new name).
    let refused = [
        (
            "a component name that is not UpperCamelCase",
            pos_in(RSDL_SYSTEM, "{ Cruise, Lane", 0, 3),
            "cruise",
        ),
        (
            "a component name another declaration of the package holds",
            pos_in(RSDL_SYSTEM, "{ Cruise, Lane", 0, 3),
            "Panel",
        ),
        (
            "an instance name that is a reserved word",
            pos_in(RSDL_SYSTEM, "Cruise.primary", 0, 9),
            "signal",
        ),
        (
            "an instance name that is not lowerCamelCase",
            pos_in(RSDL_SYSTEM, "Cruise.primary", 0, 9),
            "Main",
        ),
        (
            "an instance name the component already declares",
            pos_in(RSDL_SYSTEM, "Cruise.primary", 0, 9),
            "backup",
        ),
        (
            "a service name that is not CamelCase",
            pos_in(RSDL_SYSTEM, "offers veh.adas.Pacing", 0, 12),
            "veh.adas.speed",
        ),
    ];
    for (id, (what, cursor, new_name)) in (20..).zip(refused) {
        let response = rename_raw(&client, id, system.clone(), cursor, new_name);
        assert!(response.response_result.is_err(), "{what}: {response:?}");
    }

    shut_down(&client, 30);
    server.join().expect("thread joins").expect("clean exit");
}

/// Completion in an `.rsdl` file offers no reference where none can be
/// written: with the cursor touching the end of `offers` or `requires` the
/// keyword itself is being written, so the component line keywords are
/// offered; touching the end of `for`, nothing is offered. Nothing is offered
/// inside a plain comment, at a naming position, or right after the `}` of a
/// declaration. A partly written keyword at the start of a component line is
/// completed, and an `import` line offers what a ridl import does.
#[test]
fn rsdl_completion_offers_no_reference_where_none_can_be_written() {
    let dir = TempDir::new("rsdl-completion-none");
    let (_contracts, system) = write_rsdl_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let edited = RSDL_COMPLETION
        .replace(
            "component Lane { offers veh.adas.Keeping }",
            "component Lane { offers }",
        )
        .replace(
            "system Vehicle { Cruise,",
            "system Vehicle { // a note\n  Cruise,",
        )
        .replace(
            "veh.adas.Access,  }\n\ndeployment",
            "veh.adas.Access, /* a block */ }\n\ndeployment",
        )
        .replace(
            "package veh.topology\n",
            "package veh.topology\n// a file note\n",
        )
        .replace(
            "\n\ncomponent Lane",
            "\n\ncomponent Gate { off }\n\ncomponent Lane",
        )
        .replace(
            "import veh.adas.Flag\n",
            "import veh.adas.Flag\nimport veh.adas.\n",
        );
    did_open(&client, &system, &edited);
    let keywords = vec!["offers", "requires"];
    // (what the cursor is on, cursor, the labels offered, exactly).
    let cases: Vec<(&str, lt::Position, Vec<&str>)> = vec![
        (
            "touching `offers`",
            pos_after(&edited, "{ offers", 0),
            keywords.clone(),
        ),
        (
            "touching `requires`",
            pos_after(&edited, "requires", 0),
            keywords.clone(),
        ),
        ("touching `for`", pos_after(&edited, " for", 0), vec![]),
        (
            "a plain comment in a system body",
            pos_after(&edited, "// a note", 0),
            vec![],
        ),
        (
            "a block comment in a system body",
            pos_in(&edited, "/* a block */", 0, 4),
            vec![],
        ),
        (
            "a plain comment at the top level",
            pos_after(&edited, "// a file note", 0),
            vec![],
        ),
        (
            "the name after `component`",
            pos_after(&edited, "component ", 1),
            vec![],
        ),
        (
            "the name after `machine`",
            pos_after(&edited, "machine ", 0),
            vec![],
        ),
        (
            "right after the `}` of a component",
            pos_after(&edited, "{ offers }", 0),
            vec![],
        ),
        (
            "a partly written component line keyword",
            pos_after(&edited, "{ off", 0),
            keywords.clone(),
        ),
    ];
    for (id, (what, cursor, expected)) in (10..).zip(cases) {
        let items = complete_at(&client, id, system.clone(), cursor);
        let mut got = labels(&items);
        got.sort_unstable();
        assert_eq!(got, expected, "{what}");
    }

    // Right after the `*/` of a block comment the cursor is outside it, on a
    // member line.
    let items = complete_at(
        &client,
        29,
        system.clone(),
        pos_after(&edited, "/* a block */", 0),
    );
    assert!(labels(&items).contains(&"Cruise"), "{:?}", labels(&items));

    // An `import` line offers the public declarations of the package.
    let items = complete_at(
        &client,
        30,
        system.clone(),
        pos_after(&edited, "import veh.adas.", 2),
    );
    let got = labels(&items);
    assert!(got.contains(&"CruiseControl"), "{got:?}");

    shut_down(&client, 31);
    server.join().expect("thread joins").expect("clean exit");
}

/// The third member of the rsdl rename and completion fixtures: a package
/// that imports two components of `veh.topology`, one through an alias, and
/// an interface of `veh.adas` through an alias, and names the components in
/// a distribution.
const RSDL_EXTRA: &str = "package veh.extra\n\
\n\
import veh.topology.Cruise\n\
import veh.topology.Lane as Track\n\
import veh.adas.CruiseControl as Keeper\n\
\n\
/// The distribution.\n\
distribution Spare { Cruise, Track, veh.topology.Panel,  }\n";

/// Writes the rsdl fixture with a third member, `veh.extra`, holding
/// `extra_text`, and a typl file in `veh.topology` that declares `Speed`.
/// Returns the `(contracts, system, extra)` file URIs.
fn write_rsdl_workspace_with_extra(dir: &TempDir, extra_text: &str) -> (lt::Uri, lt::Uri, lt::Uri) {
    let (contracts, system) = write_rsdl_workspace(dir);
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"adas\", \"topology\", \"extra\"]\n",
    );
    std::fs::create_dir_all(dir.path().join("extra")).expect("create the member directory");
    dir.write(
        "extra/ridl.toml",
        "[package]\nname = \"veh.extra\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "topology/speed.typl",
        "package veh.topology\n\n/// A speed.\ntype Speed: integer\n",
    );
    let extra = uri_of(&dir.write("extra/extra.rsdl", extra_text));
    (contracts, system, extra)
}

/// Completion names a component of another package by its qualified name,
/// and an interface after `requires` matches and keeps a qualified prefix.
/// A reference whose first segment is a keyword is replaced from that
/// keyword.
#[test]
fn rsdl_completion_qualifies_across_packages() {
    let dir = TempDir::new("rsdl-completion-qualified");
    let (_contracts, system, extra) = write_rsdl_workspace_with_extra(&dir, RSDL_EXTRA);
    let (client, server) = start(uri_of(dir.path()));

    let items = complete_at(
        &client,
        10,
        extra.clone(),
        pos_after(RSDL_EXTRA, "veh.topology.Panel, ", 0),
    );
    let got = labels(&items);
    assert!(got.contains(&"veh.topology.Cruise"), "{got:?}");
    assert!(!got.contains(&"Cruise"), "{got:?}");

    let text = RSDL_COMPLETION.replace("requires LaneAssist", "requires veh.adas.La");
    did_open(&client, &system, &text);
    let start = pos_in(&text, "requires veh.adas.La", 0, 9);
    let cursor = pos_after(&text, "requires veh.adas.La", 0);
    let items = complete_at(&client, 11, system.clone(), cursor);
    let item = items
        .iter()
        .find(|item| item.label == "LaneAssist")
        .unwrap_or_else(|| panic!("the interface is offered: {:?}", labels(&items)));
    assert_eq!(item.filter_text.as_deref(), Some("veh.adas.LaneAssist"));
    let Some(lt::CompletionTextEdit::Edit(edit)) = &item.text_edit else {
        panic!("the item carries a text edit: {item:?}");
    };
    assert_eq!(edit.range, lt::Range::new(start, cursor));
    assert_eq!(edit.new_text, "veh.adas.LaneAssist");

    shut_down(&client, 12);
    server.join().expect("thread joins").expect("clean exit");
}

/// After `requires`, completion also offers `pkg.Name` for every interface of
/// a package of the workspace that the package does not see by a bare name
/// (rsdl reference §4), on the rule the checker binds a qualified interface
/// by: an interface the package already sees is offered bare only, an
/// `internal` interface of another package is not offered, and neither is an
/// interface of a package the checker does not find in the workspace (an open
/// buffer outside it).
#[test]
fn rsdl_requires_completion_offers_qualified_interfaces() {
    let dir = TempDir::new("rsdl-requires-qualified");
    let (_contracts, system, _extra) = write_rsdl_workspace_with_extra(&dir, RSDL_EXTRA);
    dir.write(
        "adas/hidden.ridl",
        "package veh.adas\n\ninternal interface Hidden {\n\x20 signal on: Flag @[100ms..1s]\n}\n",
    );
    // A package that imports one of its own interfaces under an alias binds
    // that interface under two names.
    dir.write(
        "adas/selfalias.ridl",
        "package veh.adas\n\nimport veh.adas.CruiseControl as SelfAlias\n",
    );
    dir.write(
        "topology/own.ridl",
        "package veh.topology\n\ninterface Own {\n\x20 signal on: boolean @[1s..10s]\n}\n\ninternal interface Private {\n\x20 signal on: boolean @[1s..10s]\n}\n",
    );
    dir.write(
        "extra/telemetry.ridl",
        "package veh.extra\n\ninterface Telemetry {\n\x20 signal up: boolean @[1s..10s]\n}\n\ninterface Own {\n\x20 signal up: boolean @[1s..10s]\n}\n",
    );
    let (client, server) = start(uri_of(dir.path()));

    // A buffer outside the workspace is a package the checker does not find.
    let stray = path_to_uri("/ridl-lsp-nowhere/loose.ridl").expect("an absolute synthetic path");
    did_open(
        &client,
        &stray,
        "package veh.loose\n\ninterface Loose {\n\x20 signal on: boolean @[1s..10s]\n}\n",
    );

    let text = RSDL_COMPLETION;
    did_open(&client, &system, text);
    let items = complete_at(&client, 10, system.clone(), pos_after(text, "requires ", 0));
    let got = labels(&items);
    // An interface of a package the file does not import, and one of an
    // imported package that is not imported by name.
    // Interfaces with the same name in two packages are told apart by package.
    for label in [
        "veh.extra.Telemetry",
        "veh.adas.CruiseControl",
        "veh.extra.Own",
    ] {
        assert!(got.contains(&label), "`{label}` is offered: {got:?}");
        assert_eq!(
            kind_of(&items, label),
            Some(lt::CompletionItemKind::INTERFACE)
        );
        let item = items.iter().find(|item| item.label == label);
        assert_eq!(item.and_then(|item| item.detail.as_deref()), Some(label));
    }
    // An imported interface, and one of the file's own package, `internal`
    // or not, are offered bare, not twice.
    for (bare, qualified) in [
        ("LaneAssist", "veh.adas.LaneAssist"),
        ("Own", "veh.topology.Own"),
        ("Private", "veh.topology.Private"),
    ] {
        assert!(got.contains(&bare), "`{bare}` is offered: {got:?}");
        assert!(!got.contains(&qualified), "no `{qualified}`: {got:?}");
    }
    // An interface bound under two names is offered once.
    let once = got
        .iter()
        .filter(|label| **label == "veh.adas.CruiseControl")
        .count();
    assert_eq!(once, 1, "{got:?}");
    // No internal interface of another package, no declaration that is not an
    // interface, no interface of a buffer outside the workspace (the
    // `package_of` guard), no package qualifying an interface it only imports.
    for label in [
        "veh.adas.Hidden",
        "veh.adas.Flag",
        "Hidden",
        "veh.loose.Loose",
        "veh.topology.LaneAssist",
        "veh.extra.CruiseControl",
    ] {
        assert!(!got.contains(&label), "`{label}` is not offered: {got:?}");
    }
    let mut sorted_labels = got.clone();
    sorted_labels.sort_unstable();
    assert_eq!(got, sorted_labels, "the items are sorted");
    sorted_labels.dedup();
    assert_eq!(got.len(), sorted_labels.len(), "no label twice: {got:?}");

    // A partly written qualified reference matches the item and is replaced
    // whole.
    let partial = text.replace("requires LaneAssist", "requires veh.ex");
    did_open(&client, &system, &partial);
    let start = pos_in(&partial, "requires veh.ex", 0, 9);
    let cursor = pos_after(&partial, "requires veh.ex", 0);
    let items = complete_at(&client, 11, system.clone(), cursor);
    let item = items
        .iter()
        .find(|item| item.label == "veh.extra.Telemetry")
        .unwrap_or_else(|| panic!("the interface is offered: {:?}", labels(&items)));
    let Some(lt::CompletionTextEdit::Edit(edit)) = &item.text_edit else {
        panic!("the item carries a text edit: {item:?}");
    };
    assert_eq!(edit.range, lt::Range::new(start, cursor));
    assert_eq!(edit.new_text, "veh.extra.Telemetry");

    shut_down(&client, 12);
    server.join().expect("thread joins").expect("clean exit");
}

/// After `requires`, an interface that the package imports under an alias is
/// offered by the alias only: the alias and the qualified name name one
/// interface, so the qualified name is not offered as well.
#[test]
fn rsdl_requires_completion_offers_an_aliased_interface_once() {
    let dir = TempDir::new("rsdl-requires-alias");
    let (_contracts, _system, extra) = write_rsdl_workspace_with_extra(&dir, RSDL_EXTRA);
    let (client, server) = start(uri_of(dir.path()));

    let text = "package veh.extra\n\
\n\
import veh.adas.CruiseControl as Keeper\n\
\n\
component Probe {\n\
\x20 requires \n\
}\n";
    did_open(&client, &extra, text);
    let items = complete_at(&client, 10, extra.clone(), pos_after(text, "requires ", 0));
    let got = labels(&items);
    assert!(got.contains(&"Keeper"), "`Keeper` is offered: {got:?}");
    assert!(
        !got.contains(&"veh.adas.CruiseControl"),
        "no qualified name for the aliased interface: {got:?}"
    );
    // The other interfaces of `veh.adas` stay offered by their qualified names.
    assert!(got.contains(&"veh.adas.LaneAssist"), "{got:?}");

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Completion on an `import` line in an `.rsdl` file offers the components and
/// the systems of the package whose path precedes the cursor, with the kinds
/// and details the other rsdl slots use, besides its typl and ridl
/// declarations. A distribution and a deployment are not offered: no
/// reference names one. No label is offered twice.
#[test]
fn rsdl_import_completion_offers_components_and_systems() {
    let dir = TempDir::new("rsdl-import-completion");
    let (_contracts, _system, extra) = write_rsdl_workspace_with_extra(&dir, RSDL_EXTRA);
    let (client, server) = start(uri_of(dir.path()));

    let text = "package veh.extra\nimport veh.topology.\n";
    did_open(&client, &extra, text);
    let items = complete_at(&client, 10, extra.clone(), pos(1, 19));
    let got = labels(&items);
    for name in ["Cruise", "Lane", "Panel", "Vehicle", "Speed"] {
        assert!(got.contains(&name), "{name} is offered: {got:?}");
    }
    for name in ["Adas", "Production"] {
        assert!(!got.contains(&name), "{name} is not offered: {got:?}");
    }
    let detail_of = |label: &str| {
        items
            .iter()
            .find(|item| item.label == label)
            .and_then(|item| item.detail.as_deref())
    };
    assert_eq!(
        kind_of(&items, "Cruise"),
        Some(lt::CompletionItemKind::CLASS)
    );
    assert_eq!(detail_of("Cruise"), Some("component veh.topology.Cruise"));
    assert_eq!(
        kind_of(&items, "Vehicle"),
        Some(lt::CompletionItemKind::MODULE),
    );
    assert_eq!(detail_of("Vehicle"), Some("system veh.topology.Vehicle"));
    let mut sorted_labels = got.clone();
    sorted_labels.sort_unstable();
    assert_eq!(got, sorted_labels, "the items are sorted");
    sorted_labels.dedup();
    assert_eq!(got.len(), sorted_labels.len(), "no label twice: {got:?}");

    // A cursor inside the last segment offers the same rsdl items.
    let text = "package veh.extra\nimport veh.topology.Cr\n";
    did_open(&client, &extra, text);
    let items = complete_at(&client, 13, extra.clone(), pos(1, 21));
    let got = labels(&items);
    for name in ["Cruise", "Lane", "Panel", "Vehicle"] {
        assert!(
            got.contains(&name),
            "{name} is offered mid-segment: {got:?}"
        );
    }

    // A package with no rsdl declaration offers nothing of the kind.
    let text = "package veh.extra\nimport veh.adas.\n";
    did_open(&client, &extra, text);
    let items = complete_at(&client, 11, extra.clone(), pos(1, 16));
    let got = labels(&items);
    assert!(got.contains(&"Flag"), "{got:?}");
    assert!(
        !got.contains(&"Cruise") && !got.contains(&"Vehicle"),
        "{got:?}"
    );

    shut_down(&client, 12);
    server.join().expect("thread joins").expect("clean exit");
}

/// A name that a typl declaration and an rsdl component of one package both
/// hold is offered once, as the typl declaration. The checker reports such a
/// clash (TYPL-009); completion still lists the label a single time.
#[test]
fn rsdl_import_completion_offers_a_clashing_label_once() {
    let dir = TempDir::new("rsdl-import-completion-clash");
    let (_contracts, _system, extra) = write_rsdl_workspace_with_extra(&dir, RSDL_EXTRA);
    dir.write(
        "topology/clash.typl",
        "package veh.topology\n\n/// A clash.\ntype Cruise: integer\n",
    );
    let (client, server) = start(uri_of(dir.path()));

    let text = "package veh.extra\nimport veh.topology.\n";
    did_open(&client, &extra, text);
    let items = complete_at(&client, 10, extra.clone(), pos(1, 19));
    let clashing: Vec<_> = items.iter().filter(|item| item.label == "Cruise").collect();
    assert_eq!(clashing.len(), 1, "one Cruise: {:?}", labels(&items));
    assert_eq!(
        clashing[0].detail.as_deref(),
        Some("veh.topology.Cruise"),
        "the typl declaration wins",
    );
    assert!(labels(&items).contains(&"Lane"), "{:?}", labels(&items));

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// The same import position in a `.typl` or a `.ridl` file does not offer
/// rsdl declarations: those files cannot import them.
#[test]
fn import_completion_outside_rsdl_offers_no_rsdl_declaration() {
    let dir = TempDir::new("rsdl-import-completion-other");
    let (_contracts, _system, _extra) = write_rsdl_workspace_with_extra(&dir, RSDL_EXTRA);
    let text = "package veh.extra\nimport veh.topology.\n";
    let ridl = uri_of(&dir.write("extra/other.ridl", text));
    let typl = uri_of(&dir.write("extra/other.typl", text));
    let (client, server) = start(uri_of(dir.path()));

    for (id, uri) in [(10, ridl), (11, typl)] {
        did_open(&client, &uri, text);
        let items = complete_at(&client, id, uri, pos(1, 19));
        let got = labels(&items);
        assert!(
            got.contains(&"Speed"),
            "the typl symbol is offered: {got:?}"
        );
        for name in ["Cruise", "Lane", "Panel", "Vehicle"] {
            assert!(!got.contains(&name), "{name} is not offered: {got:?}");
        }
    }

    shut_down(&client, 12);
    server.join().expect("thread joins").expect("clean exit");
}

/// Rename in an `.rsdl` file: a system from its declaration and from the
/// `for` reference; renaming to the same name; the refusals, each with its
/// reason. A name that a declaration of an affected package holds, or that an
/// import there binds, is a collision. An rsdl reference the checker binds to
/// nothing, and the name of a distribution, a
/// deployment or a machine are not renamed. A declared interface is renamed
/// by the ridl rename. A reference written through an alias keeps the alias.
#[test]
fn rsdl_rename_covers_systems_refusals_and_interfaces() {
    let dir = TempDir::new("rsdl-rename-more");
    let (contracts, system, extra) = write_rsdl_workspace_with_extra(&dir, RSDL_EXTRA);
    let (client, server) = start(uri_of(dir.path()));
    let ranges = |edit: &lt::WorkspaceEdit, uri: &lt::Uri| -> Vec<lt::Range> {
        edits_for(edit, uri)
            .into_iter()
            .map(|edit| edit.range)
            .collect()
    };
    let error = |response: Response| -> String {
        match response.response_result {
            Err(error) => error.message,
            Ok(value) => panic!("expected a refusal, got {value:?}"),
        }
    };

    // A system, from its declaration and from the `for` reference.
    let vehicle = vec![
        range_of(RSDL_SYSTEM, "Vehicle", 0),
        range_of(RSDL_SYSTEM, "Vehicle", 1),
    ];
    for (id, cursor) in [
        (10, pos_in(RSDL_SYSTEM, "system Vehicle", 0, 9)),
        (11, pos_in(RSDL_SYSTEM, "for Vehicle", 0, 5)),
    ] {
        let edit = rename_at(&client, id, system.clone(), cursor, "Car");
        assert_eq!(ranges(&edit, &system), vehicle, "cursor {cursor:?}");
    }
    assert_eq!(
        prepare_rename_at(
            &client,
            12,
            system.clone(),
            pos_in(RSDL_SYSTEM, "system Vehicle", 0, 9)
        ),
        Some(lt::PrepareRenameResponse::Range(vehicle[0])),
    );

    // Renaming to the same name edits nothing.
    let edit = rename_at(
        &client,
        13,
        system.clone(),
        pos_in(RSDL_SYSTEM, "{ Cruise, Lane", 0, 3),
        "Cruise",
    );
    assert!(ranges(&edit, &system).is_empty(), "{edit:?}");

    // A reference written through an alias keeps the alias; the import line
    // and the qualified reference are rewritten.
    let edit = rename_at(
        &client,
        14,
        system.clone(),
        pos_in(RSDL_SYSTEM, "component Lane", 0, 11),
        "Lanes",
    );
    assert_eq!(
        ranges(&edit, &extra),
        vec![range_of(RSDL_EXTRA, "Lane", 0)],
        "the import line only"
    );

    // Collisions: (what, cursor, new name).
    let cruise = pos_in(RSDL_SYSTEM, "{ Cruise, Lane", 0, 3);
    let collisions = [
        ("an rsdl component of the package", cruise, "Panel"),
        ("a deployment of the package", cruise, "Production"),
        ("a typl declaration of the package", cruise, "Speed"),
        (
            "a name an import of the package binds",
            cruise,
            "LaneAssist",
        ),
        ("a distribution of an importing package", cruise, "Spare"),
        ("an alias an importing package binds", cruise, "Keeper"),
        (
            "an instance of the same component",
            pos_in(RSDL_SYSTEM, "Cruise.primary", 0, 9),
            "backup",
        ),
    ];
    for (id, (what, cursor, new_name)) in (20..).zip(collisions) {
        let message = error(rename_raw(&client, id, system.clone(), cursor, new_name));
        assert!(message.contains("already names"), "{what}: {message}");
    }
    let message = error(rename_raw(
        &client,
        30,
        system.clone(),
        pos_in(RSDL_SYSTEM, "Cruise.primary", 0, 9),
        "back_up",
    ));
    assert!(message.contains("lowerCamelCase"), "{message}");

    // Not renameable from an `.rsdl` file: an rsdl reference the checker binds
    // to nothing (a typl type on a member line), and
    // the names of a distribution, a deployment and a machine.
    let text = RSDL_SYSTEM
        .replace(
            "import veh.adas.LaneAssist\n",
            "import veh.adas.LaneAssist\nimport veh.adas.Flag\n",
        )
        .replace("Panel, veh.adas.Access }", "Panel, veh.adas.Access, Flag }");
    did_open(&client, &system, &text);
    let refused = [
        (
            "a reference bound to nothing",
            pos_in(&text, "Access, Flag", 0, 9),
        ),
        ("a distribution", pos_in(&text, "distribution Adas", 0, 14)),
        (
            "a deployment",
            pos_in(&text, "deployment Production", 0, 12),
        ),
        ("a machine", pos_in(&text, "machine Hpc", 0, 9)),
    ];
    for (id, (what, cursor)) in (40..).zip(refused) {
        let prepared = prepare_rename_at(&client, id, system.clone(), cursor);
        assert_eq!(prepared, None, "{what}");
        let message = error(rename_raw(
            &client,
            id + 10,
            system.clone(),
            cursor,
            "Other",
        ));
        assert!(
            message.contains("no renameable symbol"),
            "{what}: {message}"
        );
    }

    // A declared interface, from a `requires` line: the ridl rename.
    let cursor = pos_in(&text, "requires LaneAssist", 0, 10);
    assert_eq!(
        prepare_rename_at(&client, 60, system.clone(), cursor),
        Some(lt::PrepareRenameResponse::Range(range_of(
            &text,
            "LaneAssist",
            1
        ))),
    );
    let edit = rename_at(&client, 61, system.clone(), cursor, "LaneKeeping");
    assert_eq!(
        ranges(&edit, &contracts),
        vec![
            range_of(RSDL_CONTRACTS, "LaneAssist", 0),
            range_of(RSDL_CONTRACTS, "LaneAssist", 1),
        ],
    );
    assert_eq!(
        ranges(&edit, &system),
        vec![
            range_of(&text, "LaneAssist", 0),
            range_of(&text, "LaneAssist", 1),
            range_of(&text, "LaneAssist", 2),
        ],
    );

    shut_down(&client, 70);
    server.join().expect("thread joins").expect("clean exit");
}

/// prepareRename and rename in an `.rsdl` file: the span is the last segment
/// of a qualified reference — a qualified interface, a qualified component,
/// and the component part of a qualified placement; an rsdl reference the
/// checker binds to nothing is refused in every slot, up to its last
/// character; the typl rename still handles an import line and a doc link,
/// and a cursor in another file is not taken for a reference of this one;
/// and the import of the renamed component does not collide with the new
/// name.
#[test]
fn rsdl_rename_spans_slots_and_fallbacks() {
    let dir = TempDir::new("rsdl-rename-spans");
    let (_contracts, system, extra) = write_rsdl_workspace_with_extra(&dir, RSDL_EXTRA);
    let (client, server) = start(uri_of(dir.path()));
    let prepared = |id: i32, uri: &lt::Uri, cursor: lt::Position| {
        prepare_rename_at(&client, id, uri.clone(), cursor).map(|response| match response {
            lt::PrepareRenameResponse::Range(range) => range,
            other => panic!("expected a range, got {other:?}"),
        })
    };

    let text = RSDL_SYSTEM
        .replace(
            "import veh.adas.LaneAssist\n",
            "import veh.adas.LaneAssist\nimport veh.adas.Flag\n",
        )
        .replace(
            "/// A component.\ncomponent Lane { offers veh.adas.Keeping }",
            "/// Keeps [LaneAssist].\ncomponent Lane { offers veh.adas.Keeping, offers Flag, requires Flag }",
        )
        .replace(
            "distribution Adas { veh.adas.Access, Cruise, Lane, Panel }",
            "distribution Adas { veh.adas.Access, Cruise, Lane, Panel, Flag }",
        )
        .replace(
            "machine Hpc { Cruise.primary, Lane, veh.adas.Access }",
            "machine Hpc { Cruise.primary, Lane, veh.adas.Access, Flag }",
        )
        .replace("Cruise.backup", "veh.topology.Cruise.backup")
        + "\ndeployment Test for Flag {}\n";
    did_open(&client, &system, &text);

    // The last segment of a qualified reference.
    let spans = [
        (
            "a qualified interface",
            &system,
            pos_in(&text, "requires veh.adas.LaneAssist", 0, 12),
            range_of(&text, "LaneAssist", 3),
        ),
        (
            "the component part of a qualified placement",
            &system,
            pos_in(&text, "veh.topology.Cruise.backup", 0, 15),
            range_of(&text, "Cruise", 4),
        ),
        (
            "a qualified component in another package",
            &extra,
            pos_in(RSDL_EXTRA, "veh.topology.Panel", 0, 2),
            range_of(RSDL_EXTRA, "Panel", 0),
        ),
        // The typl rename handles an import line and a doc link.
        (
            "an import line",
            &system,
            pos_in(&text, "import veh.adas.LaneAssist", 0, 18),
            range_of(&text, "LaneAssist", 0),
        ),
        (
            "a doc link",
            &system,
            pos_in(&text, "[LaneAssist]", 0, 3),
            range_of(&text, "LaneAssist", 2),
        ),
    ];
    for (id, (what, uri, cursor, expected)) in (10..).zip(spans) {
        assert_eq!(prepared(id, uri, cursor), Some(expected), "{what}");
    }

    // The qualified placement is renamed at its component part.
    let edit = rename_at(
        &client,
        20,
        system.clone(),
        pos_in(&text, "{ Cruise, Lane", 0, 3),
        "Cruiser",
    );
    let edits: Vec<lt::Range> = edits_for(&edit, &system)
        .into_iter()
        .map(|edit| edit.range)
        .collect();
    assert!(
        edits.contains(&range_of(&text, "Cruise", 4)),
        "the qualified placement: {edits:?}"
    );

    // An unbound `Flag` in each slot, the last character included.
    let unbound = [
        ("an `offers` line", pos_in(&text, "offers Flag", 0, 8)),
        ("a `requires` line", pos_in(&text, "requires Flag", 0, 10)),
        (
            "a distribution member line",
            pos_in(&text, "Panel, Flag }", 0, 8),
        ),
        ("a placement line", pos_in(&text, "Access, Flag }", 0, 9)),
        ("the `for` reference", pos_in(&text, "for Flag", 0, 5)),
        ("the end of a reference", pos_after(&text, "offers Flag", 0)),
    ];
    for (id, (what, cursor)) in (30..).zip(unbound) {
        assert_eq!(prepared(id, &system, cursor), None, "{what}");
    }

    // A cursor in another file, at an offset inside a reference of
    // `system.rsdl`, is on that file's import line, which the typl rename
    // handles.
    let reference = text
        .find("veh.adas.Access, Flag }")
        .expect("the placement reference");
    let header = "package veh.extra\n\n// ";
    let import = "import veh.adas.";
    let padding = reference + 2 - (header.len() + 1 + import.len());
    let other = format!(
        "{header}{}\n{import}CruiseControl as Keeper\n",
        "x".repeat(padding)
    );
    assert_eq!(other.find("CruiseControl"), Some(reference + 2));
    did_open(&client, &extra, &other);
    assert_eq!(
        prepared(40, &extra, find_pos(&other, "CruiseControl", 0)),
        Some(range_of(&other, "CruiseControl", 0)),
        "an import line in another file"
    );
    did_open(&client, &extra, RSDL_EXTRA);

    // `veh.extra` binds `Track` through the import of `Lane` itself, which the
    // rename rewrites, so renaming `Lane` to `Track` is no collision.
    let edit = rename_at(
        &client,
        41,
        system.clone(),
        pos_in(&text, "component Lane", 0, 11),
        "Track",
    );
    assert!(!edits_for(&edit, &system).is_empty(), "{edit:?}");

    shut_down(&client, 50);
    server.join().expect("thread joins").expect("clean exit");
}

/// RIDL-409 — a live `interfaces.lock` entry with no declaration — is
/// published under the lock file's own URI, on the entry's line (plan
/// decision PD-12): the checker stamps it with the index after the package's
/// files, and the server interns the lock last and carries its text.
#[test]
fn a_lock_diagnostic_is_published_under_the_lock_files_uri() {
    let dir = TempDir::new("lock");
    dir.write(
        "ridl.toml",
        "[package]\nname = \"veh.hvac\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "hvac.ridl",
        "package veh.hvac\ntype State: integer [0..1]\ninterface Cabin { signal c : State @[100ms..1s] }\n",
    );
    let lock = dir.write(
        "interfaces.lock",
        "# interfaces.lock — written by ridl lock; do not edit by hand.\nnext 3\nCabin 1\nLegacy 2\n",
    );
    let lock_uri = uri_of(&lock);
    let (client, server) = start(uri_of(dir.path()));

    let published = next_publish(&client, &lock_uri);
    assert_eq!(codes(&published.diagnostics), ["RIDL-409"]);
    let diagnostic = &published.diagnostics[0];
    assert_eq!(
        diagnostic.range,
        range((3, 0), (3, 8)),
        "the entry `Legacy 2` on the fourth line"
    );
    assert!(
        diagnostic.message.contains("--retire Legacy"),
        "the message names the fix: {}",
        diagnostic.message
    );

    shut_down(&client, 10);
    server.join().expect("thread joins").expect("clean exit");
}

/// A one-package workspace whose system has the two instances
/// `veh.Cruise/primary` and `veh.Cruise/backup`, with the given root
/// `instances.lock`, whose URI is returned.
fn write_instance_workspace(dir: &TempDir, lock: &str) -> lt::Uri {
    dir.write(
        "ridl.toml",
        "[package]\nname = \"veh\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "system.rsdl",
        "package veh\ncomponent Cruise [ instances = (primary, backup) ] {}\nsystem Vehicle { Cruise }\n",
    );
    uri_of(&dir.write("instances.lock", lock))
}

/// RSDL-314 — a live `instances.lock` entry with no instance — is published
/// under the lock file's own URI, on the entry's line, as `ridl check`
/// reports it.
#[test]
fn an_instance_lock_entry_with_no_instance_is_published_under_the_lock_files_uri() {
    let dir = TempDir::new("instance-lock-orphan");
    let lock_uri = write_instance_workspace(
        &dir,
        "# instances.lock — written by ridl lock; do not edit by hand.\nnext 4\nveh.Cruise/spare 3\n",
    );
    let (client, server) = start(uri_of(dir.path()));

    let published = next_publish(&client, &lock_uri);
    assert_eq!(codes(&published.diagnostics), ["RSDL-314"]);
    assert_eq!(
        published.diagnostics[0].range.start.line, 2,
        "the entry `veh.Cruise/spare 3` on the third line"
    );
    assert!(
        published.diagnostics[0]
            .message
            .contains("--retire veh.Cruise/spare"),
        "{}",
        published.diagnostics[0].message
    );

    shut_down(&client, 10);
    server.join().expect("thread joins").expect("clean exit");
}

/// RSDL-315 — a malformed `instances.lock` — is published under the lock
/// file's own URI.
#[test]
fn a_malformed_instance_lock_is_published_under_the_lock_files_uri() {
    let dir = TempDir::new("instance-lock-malformed");
    let lock_uri = write_instance_workspace(&dir, "next x\n");
    let (client, server) = start(uri_of(dir.path()));

    let published = next_publish(&client, &lock_uri);
    assert_eq!(codes(&published.diagnostics), ["RSDL-315"]);
    let diagnostic = &published.diagnostics[0];
    assert_eq!(
        diagnostic.range,
        lt::Range::new(pos(0, 0), pos(0, 6)),
        "the line `next x`: {}",
        diagnostic.message
    );

    shut_down(&client, 10);
    server.join().expect("thread joins").expect("clean exit");
}

// --- the service namespace (ADR-0034) --------------------------------------

/// A package whose service and interface share a name: a service is a symbol
/// of its package, so the clash is TYPL-009.
const CATALOG_CLASH: &str = "package a\n/// An interface.\ninterface Face {}\n\
                             /// A service.\nservice Face : Face\n";

/// Writes [`CATALOG_CLASH`] as a one-member workspace and returns its file URI.
fn write_catalog_workspace(dir: &TempDir) -> lt::Uri {
    dir.write("ridl.toml", "[workspace]\nmembers = [\"a\"]\n");
    std::fs::create_dir_all(dir.path().join("a")).expect("create the member directory");
    dir.write(
        "a/ridl.toml",
        "[package]\nname = \"a\"\nversion = \"1.0.0\"\n",
    );
    uri_of(&dir.write("a/a.ridl", CATALOG_CLASH))
}

/// Sends a hover request as a marker and returns the last
/// `textDocument/publishDiagnostics` list the server sent for each URI before
/// answering it, keyed by the URI's text.
fn publishes_before_answer(
    client: &Connection,
    id: i32,
) -> std::collections::HashMap<String, Vec<lt::Diagnostic>> {
    let marker = path_to_uri("/ridl-lsp-nowhere/marker.typl").expect("an absolute path");
    request::<lt::request::HoverRequest>(
        client,
        id,
        lt::HoverParams {
            text_document_position_params: text_position(marker, pos(0, 0)),
            work_done_progress_params: Default::default(),
        },
    );
    let mut published = std::collections::HashMap::new();
    loop {
        match recv(client) {
            Message::Response(_) => return published,
            Message::Notification(notification)
                if notification.method == lt::notification::PublishDiagnostics::METHOD =>
            {
                let params: lt::PublishDiagnosticsParams =
                    serde_json::from_value(notification.params).expect("valid publish params");
                published.insert(params.uri.as_str().to_string(), params.diagnostics);
            }
            _ => {}
        }
    }
}

/// A service named like an interface of its package publishes TYPL-009 on the
/// service's name and nothing else.
#[test]
fn a_service_and_an_interface_of_one_name_publish_typl_009() {
    let dir = TempDir::new("catalog");
    let a = write_catalog_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let published = publishes_before_answer(&client, 2);
    let on_a = published
        .get(a.as_str())
        .unwrap_or_else(|| panic!("nothing published on a.ridl: {published:?}"));
    assert_eq!(codes(on_a), vec!["TYPL-009"]);
    assert_eq!(on_a[0].range, range_of(CATALOG_CLASH, "Face", 1));
    assert_eq!(on_a[0].severity, Some(lt::DiagnosticSeverity::ERROR));

    shut_down(&client, 3);
    server.join().expect("thread joins").expect("clean exit");
}

/// Opens a standalone overlay from `text` and returns the server's answer to
/// `textDocument/formatting` on it, requested with `options`.
fn open_and_format(
    client: &Connection,
    id: i32,
    uri: &lt::Uri,
    text: &str,
    options: lt::FormattingOptions,
) -> Option<Vec<lt::TextEdit>> {
    let (_, language_id) = uri
        .as_str()
        .rsplit_once('.')
        .expect("a synthetic path with an extension");
    notify::<lt::notification::DidOpenTextDocument>(
        client,
        lt::DidOpenTextDocumentParams {
            text_document: lt::TextDocumentItem {
                uri: uri.clone(),
                language_id: language_id.to_string(),
                version: 0,
                text: text.to_string(),
            },
        },
    );
    format_request(client, id, uri, options)
}

/// Sends `textDocument/formatting` for `uri` and returns the server's answer.
fn format_request(
    client: &Connection,
    id: i32,
    uri: &lt::Uri,
    options: lt::FormattingOptions,
) -> Option<Vec<lt::TextEdit>> {
    request::<lt::request::Formatting>(
        client,
        id,
        lt::DocumentFormattingParams {
            text_document: lt::TextDocumentIdentifier { uri: uri.clone() },
            options,
            work_done_progress_params: Default::default(),
        },
    );
    let response = next_response(client);
    assert_eq!(response.id, RequestId::from(id));
    serde_json::from_value(response.response_result.expect("formatting succeeds"))
        .expect("a valid formatting result")
}

/// Formatting options that differ from the canonical style: eight-column
/// tabs.
fn tabs() -> lt::FormattingOptions {
    lt::FormattingOptions {
        tab_size: 8,
        insert_spaces: false,
        ..Default::default()
    }
}

/// Formatting options that differ from the canonical style: four spaces.
fn four_spaces() -> lt::FormattingOptions {
    lt::FormattingOptions {
        tab_size: 4,
        insert_spaces: true,
        ..Default::default()
    }
}

/// `textDocument/formatting` returns the `ridl fmt` rendering as one edit over
/// the whole document, picks the parse profile from the file extension,
/// returns no edit for a document already in canonical form, and returns
/// `null` for a document with parse errors. The client's `tabSize` and
/// `insertSpaces` do not change the output.
#[test]
fn formatting_replaces_the_document_with_the_ridl_fmt_rendering() {
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    let capabilities = initialize(&client, None);
    assert_eq!(
        capabilities.document_formatting_provider,
        Some(lt::OneOf::Left(true))
    );

    // A `.typl` document: the edit spans the whole input, up to the position
    // after the final newline.
    let typl = path_to_uri("/ridl-lsp-fmt/solo.typl").expect("an absolute synthetic path");
    let edits = open_and_format(
        &client,
        10,
        &typl,
        "package solo\ntype   Widget :integer[0..10]\n",
        tabs(),
    )
    .expect("a valid document is formatted");
    assert_eq!(
        edits,
        vec![lt::TextEdit {
            range: range((0, 0), (2, 0)),
            new_text: "package solo\n\ntype Widget: integer [0..10]\n".to_string(),
        }]
    );

    // A document already in canonical form needs no edit.
    let canonical =
        path_to_uri("/ridl-lsp-fmt/canonical.typl").expect("an absolute synthetic path");
    for (id, options) in [(11, tabs()), (15, four_spaces())] {
        let edits = open_and_format(
            &client,
            id,
            &canonical,
            "package solo\n\ntype Widget: integer [0..10]\n",
            options,
        );
        assert_eq!(edits, Some(Vec::new()));
    }

    // A document with no final newline and non-ASCII text on its last line:
    // the edit ends at that line's end in UTF-16 code units (`é` is one unit,
    // `😀` is two), not at a byte offset and not on a following line.
    let unicode = path_to_uri("/ridl-lsp-fmt/unicode.typl").expect("an absolute synthetic path");
    let edits = open_and_format(
        &client,
        16,
        &unicode,
        "package solo\ntype   Widget :integer[0..10] // é😀",
        tabs(),
    )
    .expect("a valid document is formatted");
    assert_eq!(
        edits,
        vec![lt::TextEdit {
            range: range((0, 0), (1, 36)),
            new_text: "package solo\n\ntype Widget: integer [0..10] // é😀\n".to_string(),
        }]
    );

    // A `.ridl` document parses under the ridl profile: `interface` is not a
    // typl declaration, so a typl parse would report errors and return `null`.
    let ridl = path_to_uri("/ridl-lsp-fmt/door.ridl").expect("an absolute synthetic path");
    let text = "package solo\ninterface Door {\n  signal open: boolean\n}\n";
    // The rendering indents `signal` with two spaces under either set of
    // client options.
    for (id, options) in [(12, tabs()), (19, four_spaces())] {
        let edits =
            open_and_format(&client, id, &ridl, text, options).expect("a valid ridl document");
        assert_eq!(
            edits,
            vec![lt::TextEdit {
                range: range((0, 0), (4, 0)),
                new_text: "package solo\n\ninterface Door {\n  signal open: boolean\n}\n"
                    .to_string(),
            }]
        );
    }

    // The same text in a `.typl` document parses under the typl profile, where
    // `interface` is an error, so the result is `null`.
    let typl_interface =
        path_to_uri("/ridl-lsp-fmt/door.typl").expect("an absolute synthetic path");
    assert_eq!(
        open_and_format(&client, 17, &typl_interface, text, tabs()),
        None
    );

    // A `.rsdl` document parses under the rsdl profile: `component` is an
    // error under the typl and ridl profiles.
    let rsdl = path_to_uri("/ridl-lsp-fmt/door.rsdl").expect("an absolute synthetic path");
    let edits = open_and_format(
        &client,
        18,
        &rsdl,
        "package solo\ncomponent Door { offers solo.Door }\n",
        tabs(),
    )
    .expect("a valid rsdl document");
    assert_eq!(
        edits,
        vec![lt::TextEdit {
            range: range((0, 0), (2, 0)),
            new_text: "package solo\n\ncomponent Door {\n  offers solo.Door\n}\n".to_string(),
        }]
    );

    // A document with parse errors is left alone.
    let broken = path_to_uri("/ridl-lsp-fmt/broken.typl").expect("an absolute synthetic path");
    assert_eq!(open_and_format(&client, 13, &broken, BROKEN, tabs()), None);

    shut_down(&client, 14);
    server.join().expect("thread joins").expect("clean exit");
}

#[test]
fn formatting_resolves_distinct_widths_and_off_for_document_paths() {
    let dir = TempDir::new("fmt-distinct-widths");
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);
    let mut documents = Vec::new();
    for (index, (setting, columns, should_break)) in [
        ("60", 60, false),
        ("60", 61, true),
        ("100", 100, false),
        ("100", 101, true),
        ("off", 200, false),
    ]
    .into_iter()
    .enumerate()
    {
        std::fs::create_dir_all(dir.path().join(format!("width-{setting}")))
            .expect("create the configuration directory");
        dir.write(
            &format!("width-{setting}/.editorconfig"),
            &format!("root = true\n[*.typl]\nmax_line_length = {setting}\n"),
        );
        let names = columns - "  pair: (: integer, : boolean)".chars().count();
        let first = "a".repeat(names / 2);
        let second = "b".repeat(names - names / 2);
        let line = format!("  pair: ({first}: integer, {second}: boolean)");
        assert_eq!(line.chars().count(), columns);
        let source =
            format!("package p\nstruct S {{ pair: ({first}:integer,{second}:boolean) }}\n");
        let field = if should_break {
            format!("  pair: (\n    {first}: integer,\n    {second}: boolean\n  )")
        } else {
            line
        };
        let expected = format!("package p\n\nstruct S {{\n{field}\n}}\n");
        let disk = "package p\nstruct OnDisk { value: integer }\n";
        let file = dir.write(&format!("width-{setting}/types-{columns}.typl"), disk);
        let uri = uri_of(&file);
        notify::<lt::notification::DidOpenTextDocument>(
            &client,
            lt::DidOpenTextDocumentParams {
                text_document: lt::TextDocumentItem {
                    uri: uri.clone(),
                    language_id: "typl".to_string(),
                    version: 0,
                    text: source,
                },
            },
        );
        documents.push((index, setting, columns, file, uri, expected, disk));
    }
    // All documents are open before the first request, including the last
    // document whose unlimited width would change the earlier finite layouts.
    for (index, setting, columns, file, uri, expected, disk) in documents {
        let id = 10 + 2 * index as i32;
        assert_eq!(
            format_request(&client, id, &uri, tabs()),
            Some(vec![lt::TextEdit {
                range: range((0, 0), (2, 0)),
                new_text: expected.clone(),
            }]),
            "resolved width {setting}, inline columns {columns}"
        );
        notify::<lt::notification::DidChangeTextDocument>(
            &client,
            lt::DidChangeTextDocumentParams {
                text_document: lt::VersionedTextDocumentIdentifier {
                    uri: uri.clone(),
                    version: 1,
                },
                content_changes: vec![lt::TextDocumentContentChangeEvent {
                    range: None,
                    range_length: None,
                    text: expected,
                }],
            },
        );
        assert_eq!(
            format_request(&client, id + 1, &uri, four_spaces()),
            Some(Vec::new()),
            "width {setting} must be a fixed point"
        );
        assert_eq!(std::fs::read_to_string(file).unwrap(), disk);
    }
    shut_down(&client, 20);
    server.join().expect("thread joins").expect("clean exit");
}

#[test]
fn formatting_reads_editorconfig_width_and_keeps_two_space_indentation() {
    let dir = TempDir::new("fmt-editorconfig");
    dir.write(
        ".editorconfig",
        "root = true\n[*.typl]\nmax_line_length = 60\nindent_size = 4\nindent_style = tab\n",
    );
    let first = "a".repeat(25);
    let second = "b".repeat(25);
    let line = format!("  pair: ({first}: integer, {second}: boolean)");
    assert_eq!(line.chars().count(), 80);
    let source = format!("package p\nstruct S {{ pair: ({first}:integer,{second}:boolean) }}\n");
    let disk = "package p\nstruct OnDisk { value: integer }\n";
    let file = dir.write("types.typl", disk);
    let uri = uri_of(&file);
    let expected = format!(
        "package p\n\nstruct S {{\n  pair: (\n    {first}: integer,\n    {second}: boolean\n  )\n}}\n"
    );
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);
    let edits = open_and_format(&client, 10, &uri, &source, tabs()).expect("valid source");
    assert_eq!(
        edits,
        vec![lt::TextEdit {
            range: range((0, 0), (2, 0)),
            new_text: expected.clone(),
        }]
    );
    notify::<lt::notification::DidChangeTextDocument>(
        &client,
        lt::DidChangeTextDocumentParams {
            text_document: lt::VersionedTextDocumentIdentifier {
                uri: uri.clone(),
                version: 1,
            },
            content_changes: vec![lt::TextDocumentContentChangeEvent {
                range: None,
                range_length: None,
                text: expected,
            }],
        },
    );
    assert_eq!(
        format_request(&client, 11, &uri, four_spaces()),
        Some(Vec::new())
    );
    assert_eq!(
        std::fs::read_to_string(file).unwrap(),
        disk,
        "formatting returns edits without writing the file"
    );
    shut_down(&client, 12);
    server.join().expect("thread joins").expect("clean exit");
}

/// A document whose lines end with a bare `\r` has one line per `\r`, as the
/// LSP specification counts lines: the formatting edit ends on the line after
/// the last `\r`, not at a large character offset on line 0.
#[test]
fn formatting_counts_a_bare_carriage_return_as_a_line_break() {
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);

    let uri = path_to_uri("/ridl-lsp-fmt/bare-cr.typl").expect("an absolute synthetic path");
    let edits = open_and_format(
        &client,
        10,
        &uri,
        "package solo\rtype   Widget :integer[0..10]\r",
        tabs(),
    )
    .expect("a valid document is formatted");
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0].range, range((0, 0), (2, 0)));

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Formatting reads the edited buffer of a workspace file, not the text
/// loaded from disk: after a `didChange`, the edit renders the new buffer, and
/// a later `didChange` that breaks the file makes the result `null`.
#[test]
fn formatting_reads_the_edited_buffer() {
    let dir = TempDir::new("format-buffer");
    let (_, app) = write_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));
    notify::<lt::notification::DidOpenTextDocument>(
        &client,
        lt::DidOpenTextDocumentParams {
            text_document: lt::TextDocumentItem {
                uri: app.clone(),
                language_id: "typl".to_string(),
                version: 0,
                text: APP.to_string(),
            },
        },
    );
    let replace_buffer = |version: i32, text: &str| {
        notify::<lt::notification::DidChangeTextDocument>(
            &client,
            lt::DidChangeTextDocumentParams {
                text_document: lt::VersionedTextDocumentIdentifier {
                    uri: app.clone(),
                    version,
                },
                content_changes: vec![lt::TextDocumentContentChangeEvent {
                    range: None,
                    range_length: None,
                    text: text.to_string(),
                }],
            },
        );
    };

    // Format the loaded text first, so the server caches a line table for the
    // file. `APP` has three lines, so the edit ends at (3, 0).
    let loaded = format_request(&client, 23, &app, tabs()).expect("APP is valid");
    assert_eq!(
        loaded.iter().map(|edit| edit.range).collect::<Vec<_>>(),
        vec![range((0, 0), (3, 0))]
    );

    // The new buffer has two lines: an edit that ends at (2, 0) shows that the
    // cached line table was replaced on `didChange`.
    replace_buffer(1, "package app\ntype   Widget :integer[0..10]\n");
    assert_eq!(
        format_request(&client, 20, &app, tabs()),
        Some(vec![lt::TextEdit {
            range: range((0, 0), (2, 0)),
            new_text: "package app\n\ntype Widget: integer [0..10]\n".to_string(),
        }])
    );

    replace_buffer(2, BROKEN);
    assert_eq!(format_request(&client, 21, &app, tabs()), None);

    shut_down(&client, 22);
    server.join().expect("thread joins").expect("clean exit");
}

const DESIGN_SOURCE: &str = "package a\ntype Speed: km/h [0.0..250.0 step 0.5]\ntype SpeedMs: m/s [0.0..100.0 step 0.5]\nstruct First { speed: Speed }\nstruct Second { speed: Speed }\nstruct Third { speed: SpeedMs }\n";

fn design_findings(diagnostics: &[lt::Diagnostic]) -> Vec<&lt::Diagnostic> {
    diagnostics
        .iter()
        .filter(|d| d.code == Some(lt::NumberOrString::String("TYPL-222".to_string())))
        .collect()
}

/// A request after the notifications is a barrier for this synchronous server.
fn published_before_barrier(
    client: &Connection,
    id: i32,
    uri: &lt::Uri,
) -> Vec<lt::PublishDiagnosticsParams> {
    request::<lt::request::HoverRequest>(
        client,
        id,
        lt::HoverParams {
            text_document_position_params: text_position(uri.clone(), pos(0, 0)),
            work_done_progress_params: Default::default(),
        },
    );
    let mut publishes = Vec::new();
    loop {
        match recv(client) {
            Message::Response(response) => {
                assert_eq!(response.id, RequestId::from(id));
                assert!(response.response_result.is_ok());
                return publishes;
            }
            Message::Notification(notification)
                if notification.method == lt::notification::PublishDiagnostics::METHOD =>
            {
                publishes.push(serde_json::from_value(notification.params).unwrap());
            }
            _ => {}
        }
    }
}

#[test]
fn design_lints_recompute_workspace_overlays_and_isolate_standalone_sources() {
    let dir = TempDir::new("design-lints");
    dir.write("ridl.toml", "[workspace]\nmembers = [\"a\", \"b\"]\n");
    std::fs::create_dir(dir.path().join("a")).unwrap();
    std::fs::create_dir(dir.path().join("b")).unwrap();
    dir.write(
        "a/ridl.toml",
        "[package]\nname = \"a\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "b/ridl.toml",
        "[package]\nname = \"b\"\nversion = \"1.0.0\"\n",
    );
    dir.write("a/source.ridl", "package a\ntype Speed: km/h [0.0..250.0 step 0.5]\nstruct First { speed: Speed }\nstruct Second { speed: Speed }\n");
    let source =
        "package b\ntype SpeedMs: m/s [0.0..100.0 step 0.5]\nstruct Third { speed: SpeedMs }\n";
    let file = dir.write("b/source.ridl", source);
    let uri = uri_of(&file);
    let expected =
        ridlc::compile_workspace(&mut ridl_core::RidlDatabase::default(), dir.path()).unwrap();
    let expected = expected
        .diagnostics
        .iter()
        .find(|d| d.code.as_str() == "TYPL-222")
        .expect("CLI/MCP compile path reports the unit conflict");
    assert_eq!(expected.severity, ridl_core::diag::Severity::Info);
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, Some(uri_of(dir.path())));
    let initial = next_publish(&client, &uri);
    let found = design_findings(&initial.diagnostics);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].message, expected.message);
    assert_eq!(found[0].range, range((2, 15), (2, 20)));
    assert_eq!(found[0].severity, Some(lt::DiagnosticSeverity::INFORMATION));

    let clean = source.replace("m/s", "km/h");
    notify::<lt::notification::DidOpenTextDocument>(
        &client,
        lt::DidOpenTextDocumentParams {
            text_document: lt::TextDocumentItem {
                uri: uri.clone(),
                language_id: "ridl".to_string(),
                version: 1,
                text: clean,
            },
        },
    );
    assert!(design_findings(&next_publish(&client, &uri).diagnostics).is_empty());
    let edited = format!("// Unsaved line shifts the diagnostic\n{source}");
    notify::<lt::notification::DidChangeTextDocument>(
        &client,
        lt::DidChangeTextDocumentParams {
            text_document: lt::VersionedTextDocumentIdentifier {
                uri: uri.clone(),
                version: 2,
            },
            content_changes: vec![lt::TextDocumentContentChangeEvent {
                range: None,
                range_length: None,
                text: edited,
            }],
        },
    );
    let changed = next_publish(&client, &uri);
    assert_eq!(
        design_findings(&changed.diagnostics)[0].range,
        range((3, 15), (3, 20))
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), source);

    let outside = TempDir::new("design-standalone");
    // Two m/s sites and one km/h site: combining this with the workspace
    // changes its majority and therefore the number and sites of findings.
    let standalone = DESIGN_SOURCE
        .replace("speed: SpeedMs }", "speed: Speed }")
        .replacen("speed: Speed }", "speed: SpeedMs }", 2);
    let outside_uri = uri_of(&outside.path().join("source.ridl"));
    notify::<lt::notification::DidOpenTextDocument>(
        &client,
        lt::DidOpenTextDocumentParams {
            text_document: lt::TextDocumentItem {
                uri: outside_uri.clone(),
                language_id: "ridl".to_string(),
                version: 1,
                text: standalone,
            },
        },
    );
    let publishes = published_before_barrier(&client, 20, &uri);
    let workspace = publishes
        .iter()
        .find(|p| p.uri == uri)
        .expect("workspace is recomputed");
    assert_eq!(design_findings(&workspace.diagnostics).len(), 1);
    assert_eq!(
        design_findings(&workspace.diagnostics)[0].range,
        range((3, 15), (3, 20))
    );
    let standalone = publishes
        .iter()
        .find(|p| p.uri == outside_uri)
        .expect("standalone finding has its own URI");
    assert_eq!(design_findings(&standalone.diagnostics).len(), 1);
    assert_eq!(
        design_findings(&standalone.diagnostics)[0].range,
        range((5, 15), (5, 20))
    );
    assert_eq!(
        design_findings(&standalone.diagnostics)[0].message,
        "`speed` uses `km/h` here; elsewhere `speed` uses `m/s`"
    );
    shut_down(&client, 21);
    server.join().unwrap().unwrap();
}

#[test]
fn design_lints_apply_allow_and_deny_before_publishing() {
    for (level, count, severity) in [
        ("allow", 0, None),
        ("deny", 1, Some(lt::DiagnosticSeverity::ERROR)),
    ] {
        let dir = TempDir::new("design-levels");
        dir.write("ridl.toml", &format!("[package]\nname = \"a\"\nversion = \"1.0.0\"\n[lints]\ninconsistent-unit = \"{level}\"\n"));
        let uri = uri_of(&dir.write("source.ridl", DESIGN_SOURCE));
        let (server_side, client) = Connection::memory();
        let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
        initialize(&client, Some(uri_of(dir.path())));
        let publishes = published_before_barrier(&client, 20, &uri);
        let findings: Vec<_> = publishes
            .iter()
            .filter(|p| p.uri == uri)
            .flat_map(|p| design_findings(&p.diagnostics))
            .collect();
        assert_eq!(findings.len(), count, "{level}: {publishes:?}");
        if let Some(finding) = findings.first() {
            assert_eq!(finding.severity, severity);
            assert_eq!(finding.range, range((5, 15), (5, 20)));
        }
        shut_down(&client, 21);
        server.join().unwrap().unwrap();
    }
}

#[test]
fn design_lints_keep_two_standalone_overlays_separate() {
    let first_dir = TempDir::new("design-first-overlay");
    let second_dir = TempDir::new("design-second-overlay");
    let first_uri = uri_of(&first_dir.path().join("source.ridl"));
    let second_uri = uri_of(&second_dir.path().join("source.ridl"));
    let second_source = DESIGN_SOURCE
        .replace("speed: SpeedMs }", "speed: Speed }")
        .replacen("speed: Speed }", "speed: SpeedMs }", 2);
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);
    for (uri, source, barrier) in [
        (&first_uri, DESIGN_SOURCE, 20),
        (&second_uri, second_source.as_str(), 21),
    ] {
        notify::<lt::notification::DidOpenTextDocument>(
            &client,
            lt::DidOpenTextDocumentParams {
                text_document: lt::TextDocumentItem {
                    uri: uri.clone(),
                    language_id: "ridl".to_string(),
                    version: 1,
                    text: source.to_string(),
                },
            },
        );
        let publishes = published_before_barrier(&client, barrier, uri);
        // The second open recomputes both buffers. Their opposite majorities
        // must each still produce one finding at the third struct.
        for (expected_uri, expected_message) in [
            (
                &first_uri,
                "`speed` uses `m/s` here; elsewhere `speed` uses `km/h`",
            ),
            (
                &second_uri,
                "`speed` uses `km/h` here; elsewhere `speed` uses `m/s`",
            ),
        ]
        .into_iter()
        .take(if barrier == 20 { 1 } else { 2 })
        {
            let publish = publishes
                .iter()
                .find(|p| &p.uri == expected_uri)
                .expect("each open source is published");
            let found = design_findings(&publish.diagnostics);
            assert_eq!(found.len(), 1, "{publishes:?}");
            assert_eq!(found[0].message, expected_message);
            assert_eq!(found[0].range, range((5, 15), (5, 20)));
            assert_eq!(found[0].severity, Some(lt::DiagnosticSeverity::INFORMATION));
        }
    }
    shut_down(&client, 22);
    server.join().unwrap().unwrap();
}

// --- docs in the source: hover, completion and quick fixes (ADR-0026) ------

/// The vocabulary of the docs fixture: a doc on a type, an enum value, an
/// enumset bit, a struct field, a union arm, and a declaration with every
/// tag that hover shows. `LIMIT`'s doc holds a two-byte `ö` and a `ß` before
/// its link, so the link's byte offset and its character offset differ.
const DOC_VOCAB: &str = "package veh.common\n\
\n\
/// Vehicle speed over ground.\n\
type Speed : km/h [0.0..250.0 step 0.5]\n\
\n\
/// A gear selector position.\n\
enum Gear {\n\
\x20 /// Parked.\n\
\x20 PARK = 1\n\
\x20 /// Driving forward.\n\
\x20 DRIVE = 2\n\
}\n\
\n\
/// Explicit bits.\n\
enumset Flags {\n\
\x20 /// The first bit.\n\
\x20 FIRST = 0\n\
}\n\
\n\
/// One motion sample.\n\
struct Motion {\n\
\x20 /// Current speed.\n\
\x20 speed: Speed\n\
\x20 /// The gear in use, a [Gear].\n\
\x20 gear: Gear\n\
}\n\
\n\
/// Either reading.\n\
union Reading {\n\
\x20 /// A speed reading.\n\
\x20 speed: Speed\n\
}\n\
\n\
/// Gr\u{f6}\u{df}e: [Speed]\n\
const LIMIT : Speed = 100.0\n\
\n\
/// An old speed.\n\
/// @since 1.1\n\
/// @labels QM\n\
/// @deprecated \"use Speed\"\n\
type OldSpeed : km/h [0.0..100.0]\n";

/// The contract of the docs fixture: a command with one documented
/// parameter and one parameter without a doc.
const DOC_CONTRACT: &str = "package veh.adas\n\
\n\
import veh.common.Speed\n\
\n\
/// Cruise control.\n\
interface CruiseControl {\n\
\x20 /// Sets the target.\n\
\x20 command setTarget(\n\
\x20   /// The target to hold.\n\
\x20   target: Speed\n\
\x20   limit: Speed\n\
\x20 ) @[..50ms]\n\
}\n";

/// Writes the docs fixture as a two-member workspace and returns the
/// `(vocabulary, contract)` file URIs.
fn write_doc_workspace(dir: &TempDir) -> (lt::Uri, lt::Uri) {
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"veh-common\", \"adas\"]\n",
    );
    for (member, package) in [("veh-common", "veh.common"), ("adas", "veh.adas")] {
        std::fs::create_dir_all(dir.path().join(member)).expect("create the member directory");
        dir.write(
            &format!("{member}/ridl.toml"),
            &format!("[package]\nname = \"{package}\"\nversion = \"1.0.0\"\n"),
        );
    }
    let vocab = dir.write("veh-common/lib.typl", DOC_VOCAB);
    let contract = dir.write("adas/adas.ridl", DOC_CONTRACT);
    (uri_of(&vocab), uri_of(&contract))
}

/// Hover on a struct field shows its doc, then a **Contract** list with the
/// rules of its type, `Speed`.
#[test]
fn hover_on_a_field_shows_doc_and_contract() {
    let dir = TempDir::new("doc-field");
    let (vocab, _contract) = write_doc_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let value = hover_markdown(&client, 10, vocab, pos_in(DOC_VOCAB, "speed: Speed", 0, 1));
    assert!(value.contains("speed"), "names the field: {value}");
    assert!(value.contains("#1"), "keeps the ordinal: {value}");
    let doc = value.find("Current speed.").expect("the field's doc");
    let contract = value.find("**Contract**").expect("a Contract section");
    assert!(doc < contract, "the doc comes before the Contract: {value}");
    assert!(
        value[contract..].contains("- range 0 ..= 250"),
        "the range of `Speed`: {value}"
    );
    assert!(
        value[contract..].contains("- unit km/h"),
        "the unit of `Speed`: {value}"
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on an enum value, an enumset bit, a union arm and a documented
/// parameter shows the doc of each.
#[test]
fn hover_on_an_enum_value_union_arm_and_parameter() {
    let dir = TempDir::new("doc-members");
    let (vocab, contract) = write_doc_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let value = hover_markdown(&client, 10, vocab.clone(), pos_in(DOC_VOCAB, "PARK", 0, 1));
    assert!(value.contains("PARK"), "names the value: {value}");
    assert!(value.contains("Parked."), "the value's doc: {value}");
    assert!(
        !value.contains("Driving forward."),
        "only this value: {value}"
    );

    let value = hover_markdown(&client, 11, vocab.clone(), pos_in(DOC_VOCAB, "FIRST", 0, 1));
    assert!(value.contains("The first bit."), "the bit's doc: {value}");

    // The union arm `speed`, the second `speed: Speed` in the file.
    let value = hover_markdown(&client, 12, vocab, pos_in(DOC_VOCAB, "speed: Speed", 1, 1));
    assert!(value.contains("A speed reading."), "the arm's doc: {value}");
    assert!(!value.contains("Current speed."), "not the field: {value}");

    let value = hover_markdown(
        &client,
        13,
        contract,
        pos_in(DOC_CONTRACT, "target: Speed", 0, 1),
    );
    assert!(
        value.contains("The target to hold."),
        "the parameter's doc: {value}"
    );
    assert!(
        !value.contains("From `Speed`:"),
        "a documented parameter does not fall back: {value}"
    );
    assert!(
        value.contains("**Contract**") && value.contains("- range 0 ..= 250"),
        "the parameter's type rules: {value}"
    );

    shut_down(&client, 14);
    server.join().expect("thread joins").expect("clean exit");
}

/// A parameter with no doc shows the doc of its type under the line
/// "From `Speed`:".
#[test]
fn hover_on_a_parameter_without_doc_falls_back_to_its_type() {
    let dir = TempDir::new("doc-param");
    let (_vocab, contract) = write_doc_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let value = hover_markdown(
        &client,
        10,
        contract,
        pos_in(DOC_CONTRACT, "limit: Speed", 0, 1),
    );
    let from = value.find("From `Speed`:").expect("the fallback line");
    let doc = value
        .find("Vehicle speed over ground.")
        .expect("the type's doc");
    assert!(from < doc, "the type's doc follows the line: {value}");

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// A doc link renders as a Markdown link to the target's file, with a
/// 1-based line fragment.
#[test]
fn hover_renders_a_doc_link_as_a_markdown_link() {
    let dir = TempDir::new("doc-link");
    let (vocab, _contract) = write_doc_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let value = hover_markdown(
        &client,
        10,
        vocab.clone(),
        pos_in(DOC_VOCAB, "gear: Gear", 0, 1),
    );
    let line = find_pos(DOC_VOCAB, "enum Gear", 0).line + 1;
    let expected = format!("The gear in use, a [Gear]({}#L{line}).", vocab.as_str());
    assert!(
        value.contains(&expected),
        "expected `{expected}` in: {value}"
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// The doc link after `Größe: ` is replaced at its byte offset, and its
/// target line is the line of `type Speed` (Review Focus 3).
#[test]
fn hover_link_after_multibyte_text() {
    let dir = TempDir::new("doc-utf8");
    let (vocab, _contract) = write_doc_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let value = hover_markdown(&client, 10, vocab.clone(), pos_in(DOC_VOCAB, "LIMIT", 0, 1));
    let line = find_pos(DOC_VOCAB, "type Speed", 0).line + 1;
    let expected = format!("Gr\u{f6}\u{df}e: [Speed]({}#L{line})", vocab.as_str());
    assert!(
        value.contains(&expected),
        "expected `{expected}` in: {value}"
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover shows, in order: the signature, the doc, the Contract, then
/// `@since`, the labels and the deprecation reason.
#[test]
fn hover_shows_since_labels_and_deprecation_in_order() {
    let dir = TempDir::new("doc-order");
    let (vocab, _contract) = write_doc_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let value = hover_markdown(&client, 10, vocab, pos_in(DOC_VOCAB, "OldSpeed", 0, 1));
    let positions: Vec<usize> = [
        "type veh.common.OldSpeed",
        "An old speed.",
        "**Contract**",
        "**Since:** 1.1",
        "**Labels:** QM",
        "**Deprecated:** use Speed",
    ]
    .iter()
    .map(|part| {
        value
            .find(part)
            .unwrap_or_else(|| panic!("`{part}` in: {value}"))
    })
    .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "the sections are in order: {value}"
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on an rsdl component — on a reference to it and on its own name —
/// shows its doc; hover on the system shows the system's doc.
#[test]
fn hover_on_an_rsdl_component_shows_its_doc() {
    let dir = TempDir::new("doc-rsdl");
    let (_contracts, system) = write_rsdl_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let value = hover_markdown(
        &client,
        10,
        system.clone(),
        pos_in(RSDL_SYSTEM, "{ Cruise, Lane", 0, 3),
    );
    assert!(value.contains("component veh.topology.Cruise"), "{value}");
    assert!(
        value.contains("A component."),
        "the component's doc: {value}"
    );

    let value = hover_markdown(
        &client,
        11,
        system.clone(),
        pos_in(RSDL_SYSTEM, "component Lane", 0, 11),
    );
    assert!(value.contains("component veh.topology.Lane"), "{value}");
    assert!(
        value.contains("A component."),
        "the declaration's doc: {value}"
    );

    let value = hover_markdown(
        &client,
        12,
        system,
        pos_in(RSDL_SYSTEM, "for Vehicle", 0, 5),
    );
    assert!(value.contains("The system."), "the system's doc: {value}");

    shut_down(&client, 13);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on an interface's name shows its doc.
#[test]
fn hover_on_an_interface_shows_its_doc() {
    let dir = TempDir::new("doc-interface");
    let (_vocab, contract) = write_doc_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let value = hover_markdown(
        &client,
        10,
        contract,
        pos_in(DOC_CONTRACT, "CruiseControl", 0, 1),
    );
    assert!(
        value.contains("interface veh.adas.CruiseControl"),
        "{value}"
    );
    assert!(
        value.contains("Cruise control."),
        "the interface's doc: {value}"
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on the name of a distribution, a deployment and a machine shows the
/// doc of each, and hover on a body line with a doc shows that doc below the
/// hover of the declaration the line names.
#[test]
fn hover_on_rsdl_declaration_names_and_lines_shows_their_docs() {
    let dir = TempDir::new("doc-rsdl-names");
    let (_contracts, _system) = write_rsdl_workspace(&dir);
    let text = RSDL_SYSTEM.replace(
        "system Vehicle { Cruise,",
        "system Vehicle {\n  /// Cruise is on board.\n  Cruise,",
    );
    let system = uri_of(&dir.write("topology/system.rsdl", &text));
    let (client, server) = start(uri_of(dir.path()));

    let cases: [(i32, &str, &str); 3] = [
        (10, "distribution Adas", "The distribution."),
        (11, "deployment Production", "The deployment."),
        (12, "machine Hpc", "A machine."),
    ];
    for (id, needle, doc) in cases {
        let (keyword, name) = needle.split_once(' ').expect("a keyword and a name");
        let cursor = pos_in(&text, needle, 0, keyword.len() as u32 + 2);
        let value = hover_markdown(&client, id, system.clone(), cursor);
        assert!(
            value.contains(&format!("{keyword} veh.topology.")),
            "{value}"
        );
        assert!(value.contains(name), "{value}");
        assert!(value.contains(doc), "`{doc}` at `{needle}`: {value}");
    }

    let value = hover_markdown(&client, 13, system, pos_in(&text, "  Cruise,", 0, 3));
    let component = value
        .find("component veh.topology.Cruise")
        .expect("the component's hover");
    let line = value.find("Cruise is on board.").expect("the line's doc");
    assert!(component < line, "the line's doc follows: {value}");

    shut_down(&client, 14);
    server.join().expect("thread joins").expect("clean exit");
}

/// A completion item for a named type carries the type's doc as its
/// `documentation`, without the Contract list.
#[test]
fn completion_items_carry_documentation() {
    let uri = path_to_uri("/ridl-lsp-complete-doc/types.typl").expect("an absolute synthetic path");
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);

    // `struct Holder { item: }` on line 3; a cursor at column 22 sits just
    // past `: `.
    let text =
        "package demo\n/// Vehicle speed.\ntype Speed: integer [0..10]\nstruct Holder { item: }\n";
    did_open(&client, &uri, text);
    let items = complete_at(&client, 10, uri.clone(), pos(3, 22));
    let speed = items
        .iter()
        .find(|item| item.label == "Speed")
        .expect("`Speed` is offered");
    let documentation = match &speed.documentation {
        Some(lt::Documentation::MarkupContent(markup)) => {
            assert_eq!(markup.kind, lt::MarkupKind::Markdown);
            markup.value.clone()
        }
        other => panic!("expected markdown documentation, got {other:?}"),
    };
    assert_eq!(documentation, "Vehicle speed.");
    assert!(!documentation.contains("Contract"));

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Sends a code-action request over `range` and returns the quick fixes.
fn code_actions_at(
    client: &Connection,
    id: i32,
    uri: &lt::Uri,
    range: lt::Range,
) -> Vec<lt::CodeAction> {
    request::<lt::request::CodeActionRequest>(
        client,
        id,
        lt::CodeActionParams {
            text_document: lt::TextDocumentIdentifier { uri: uri.clone() },
            range,
            context: lt::CodeActionContext::default(),
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        },
    );
    let response = next_response(client);
    let actions: Vec<lt::CodeActionOrCommand> =
        serde_json::from_value(response.response_result.expect("code actions succeed"))
            .expect("a valid code action list");
    actions
        .into_iter()
        .map(|action| match action {
            lt::CodeActionOrCommand::CodeAction(action) => action,
            other => panic!("expected a code action, got {other:?}"),
        })
        .collect()
}

/// The one text edit a quick fix makes in `uri`.
fn single_edit(action: &lt::CodeAction, uri: &lt::Uri) -> lt::TextEdit {
    let edits = edits_for(action.edit.as_ref().expect("the fix edits"), uri);
    assert_eq!(edits.len(), 1, "one edit: {edits:?}");
    edits[0].clone()
}

/// A `missing-docs` (TYPL-406) diagnostic offers a quick fix that inserts a
/// `///` line above the item, at the item's indentation.
#[test]
fn missing_docs_offers_a_quick_fix_that_inserts_a_doc_line() {
    let dir = TempDir::new("doc-fix-406");
    dir.write(
        "ridl.toml",
        "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n",
    );
    let text = "package demo\n\n/// A holder.\nstruct Holder {\n  item: integer\n}\n";
    let file = uri_of(&dir.write("demo.typl", text));
    let (client, server) = start(uri_of(dir.path()));

    let published = next_publish(&client, &file);
    let diagnostic = published
        .diagnostics
        .iter()
        .find(|d| d.code == Some(lt::NumberOrString::String("TYPL-406".to_string())))
        .expect("TYPL-406 on the undocumented field");
    assert_eq!(diagnostic.range, range_of(text, "item", 0));

    let actions = code_actions_at(&client, 10, &file, diagnostic.range);
    assert_eq!(actions.len(), 1, "one quick fix: {actions:?}");
    assert_eq!(actions[0].kind, Some(lt::CodeActionKind::QUICKFIX));
    let edit = single_edit(&actions[0], &file);
    assert_eq!(
        edit.range,
        range((4, 0), (4, 0)),
        "at the start of the line"
    );
    assert_eq!(edit.new_text, "  /// \n", "a `///` line at the indentation");

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// A `doc-comment-style` (TYPL-410) diagnostic, raised with the lint at
/// `warn`, offers a quick fix that rewrites the `/** */` comment as `///`
/// lines.
#[test]
fn doc_comment_style_offers_a_quick_fix_that_rewrites_the_comment() {
    let dir = TempDir::new("doc-fix-410");
    dir.write(
        "ridl.toml",
        "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n\n[lints]\ndoc-comment-style = \"warn\"\n",
    );
    let text = "package demo\n\n/**\n * A speed.\n * In km/h.\n */\ntype Speed: integer [0..10]\n";
    let file = uri_of(&dir.write("demo.typl", text));
    let (client, server) = start(uri_of(dir.path()));

    let published = next_publish(&client, &file);
    let diagnostic = published
        .diagnostics
        .iter()
        .find(|d| d.code == Some(lt::NumberOrString::String("TYPL-410".to_string())))
        .expect("TYPL-410 at `warn`");
    assert_eq!(diagnostic.severity, Some(lt::DiagnosticSeverity::WARNING));
    assert_eq!(diagnostic.range, range((2, 0), (5, 3)), "the whole comment");

    let actions = code_actions_at(&client, 10, &file, diagnostic.range);
    assert_eq!(actions.len(), 1, "one quick fix: {actions:?}");
    let edit = single_edit(&actions[0], &file);
    assert_eq!(edit.range, range((2, 0), (5, 3)));
    assert_eq!(edit.new_text, "/// A speed.\n/// In km/h.");

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// A single-package workspace with an untimed signal, which draws RIDL-100
/// (`missing-timing`, a Warning by default), and `directive` on the line
/// before the signal.
fn directive_source(directive: &str) -> String {
    format!(
        "package demo\n\ntype Speed: integer [0..300]\n\ninterface Sensor {{\n  {directive}\n  signal speed: Speed\n}}\n"
    )
}

/// The `(code, line)` pairs of the last publish for `uri` in `publishes`,
/// without TYPL-406 (`missing-docs`): the fixture has no docs.
fn published_code_lines(
    publishes: &[lt::PublishDiagnosticsParams],
    uri: &lt::Uri,
) -> Vec<(String, u32)> {
    let last = publishes
        .iter()
        .rev()
        .find(|p| p.uri == *uri)
        .unwrap_or_else(|| panic!("nothing published for {uri:?}: {publishes:?}"));
    let mut pairs: Vec<_> = last
        .diagnostics
        .iter()
        .filter_map(|d| match &d.code {
            Some(lt::NumberOrString::String(code)) if code != "TYPL-406" => {
                Some((code.clone(), d.range.start.line))
            }
            _ => None,
        })
        .collect();
    pairs.sort();
    pairs
}

/// Starts a server over a one-file workspace holding `source`, and returns
/// what it published for the file before answering a barrier request.
fn directive_publishes(source: &str) -> (Vec<(String, u32)>, lt::Uri) {
    let dir = TempDir::new("directive");
    dir.write(
        "ridl.toml",
        "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n",
    );
    let uri = uri_of(&dir.write("demo.ridl", source));
    let (client, server) = start(uri_of(dir.path()));
    let publishes = published_before_barrier(&client, 20, &uri);
    let pairs = published_code_lines(&publishes, &uri);
    shut_down(&client, 21);
    server.join().expect("thread joins").expect("clean exit");
    (pairs, uri)
}

/// A directive that allows a lint removes it before publishing, and is not
/// reported as unused (ADR-0024 decisions 6 and 19).
#[test]
fn directive_allowed_lint_is_not_published() {
    let (pairs, _) = directive_publishes(&directive_source(
        "// lint: allow missing-timing -- timing comes later",
    ));
    assert_eq!(pairs, Vec::<(String, u32)>::new());
}

/// A directive that names a lint the file does not draw is published as
/// TYPL-411 (Info) on its own line, and the lint it did not match stays.
#[test]
fn unused_directive_is_published_as_typl_411() {
    let dir = TempDir::new("directive-unused");
    dir.write(
        "ridl.toml",
        "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n",
    );
    let uri = uri_of(&dir.write(
        "demo.ridl",
        &directive_source("// lint: allow unbounded-float -- nothing to allow"),
    ));
    let (client, server) = start(uri_of(dir.path()));
    let publishes = published_before_barrier(&client, 20, &uri);
    let last = publishes.iter().rev().find(|p| p.uri == uri).unwrap();
    let unused = last
        .diagnostics
        .iter()
        .find(|d| d.code == Some(lt::NumberOrString::String("TYPL-411".to_string())))
        .unwrap_or_else(|| panic!("TYPL-411 published: {last:?}"));
    assert_eq!(unused.severity, Some(lt::DiagnosticSeverity::INFORMATION));
    assert_eq!(unused.range.start.line, 5, "the directive's line");
    assert_eq!(
        published_code_lines(&publishes, &uri),
        vec![("RIDL-100".to_string(), 6), ("TYPL-411".to_string(), 5)],
    );
    shut_down(&client, 21);
    server.join().expect("thread joins").expect("clean exit");
}

/// A malformed directive is published as TYPL-412 and allows nothing.
#[test]
fn malformed_directive_is_published_as_typl_412() {
    let (pairs, _) = directive_publishes(&directive_source("// lint: allow missing-timing"));
    assert_eq!(
        pairs,
        vec![("RIDL-100".to_string(), 6), ("TYPL-412".to_string(), 5)],
    );
}

/// An unsaved edit above the directive moves it: the directive is read from
/// the buffer, so it still allows the lint, and the published lines follow
/// the edit.
#[test]
fn unsaved_edit_moves_the_directive_scope() {
    let dir = TempDir::new("directive-overlay");
    dir.write(
        "ridl.toml",
        "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n",
    );
    let on_disk = directive_source("// lint: allow missing-timing -- timing comes later");
    let uri = uri_of(&dir.write("demo.ridl", &on_disk));
    let (client, server) = start(uri_of(dir.path()));
    let before = published_before_barrier(&client, 20, &uri);
    assert_eq!(published_code_lines(&before, &uri), Vec::new());

    let edited = on_disk.replacen("package demo\n", "package demo\n// a note\n// another\n", 1);
    did_open(&client, &uri, &edited);
    let after = published_before_barrier(&client, 21, &uri);
    assert_eq!(
        published_code_lines(&after, &uri),
        Vec::new(),
        "the directive still allows the lint after the lines above it move"
    );

    // The same edit with the directive removed draws the lint on its new line.
    let without = edited.replacen(
        "  // lint: allow missing-timing -- timing comes later\n",
        "",
        1,
    );
    did_open(&client, &uri, &without);
    let last = published_before_barrier(&client, 22, &uri);
    assert_eq!(
        published_code_lines(&last, &uri),
        vec![("RIDL-100".to_string(), 7)],
    );
    shut_down(&client, 23);
    server.join().expect("thread joins").expect("clean exit");
}

/// A package whose contract clauses use members: parameters, an interaction
/// of the same shape, and enum values, bare and qualified.
const CONTRACT_USES: &str = "package demo\n\
\n\
/// A speed.\n\
type Speed : km/h [0.0..250.0]\n\
\n\
/// A gear.\n\
enum Gear {\n\
\x20 /// Parked.\n\
\x20 PARK = 1\n\
\x20 /// Driving.\n\
\x20 DRIVE = 2\n\
}\n\
\n\
/// The controls.\n\
interface Controls {\n\
\x20 /// The current speed.\n\
\x20 signal currentSpeed : Speed @10ms\n\
\x20 /// Sets the target.\n\
\x20 command setTarget(\n\
\x20   /// The target to hold.\n\
\x20   target: Speed\n\
\x20   limit: Speed\n\
\x20 ) [\n\
\x20   require target <= limit\n\
\x20 ] @[..50ms]\n\
\x20 /// Sets the gear.\n\
\x20 command setGear(position: Gear) [\n\
\x20   require position != Gear.PARK || currentSpeed == 0.0\n\
\x20   require position != demo.Gear.DRIVE\n\
\x20 ] @[..50ms]\n\
}\n";

/// Writes `text` as the one file of a single-package workspace `demo` and
/// returns its URI.
fn write_demo_file(dir: &TempDir, name: &str, text: &str) -> lt::Uri {
    dir.write(
        "ridl.toml",
        "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n",
    );
    uri_of(&dir.write(name, text))
}

/// Hover on a parameter used in a `require` clause shows the parameter's
/// hover: its own doc, or the doc of its type when it has none.
#[test]
fn hover_on_a_parameter_used_in_a_contract() {
    let dir = TempDir::new("doc-use-param");
    let file = write_demo_file(&dir, "demo.ridl", CONTRACT_USES);
    let (client, server) = start(uri_of(dir.path()));

    let value = hover_markdown(
        &client,
        10,
        file.clone(),
        pos_in(CONTRACT_USES, "target <= limit", 0, 1),
    );
    assert!(value.contains("param Controls.setTarget.target"), "{value}");
    assert!(value.contains("The target to hold."), "{value}");

    let value = hover_markdown(&client, 11, file, pos_in(CONTRACT_USES, "limit\n", 0, 1));
    assert!(value.contains("param Controls.setTarget.limit"), "{value}");
    assert!(value.contains("From `Speed`:"), "{value}");

    shut_down(&client, 12);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on an interaction of the same shape read in a `require` clause
/// shows the interaction's hover.
#[test]
fn hover_on_an_interaction_used_in_a_contract() {
    let dir = TempDir::new("doc-use-signal");
    let file = write_demo_file(&dir, "demo.ridl", CONTRACT_USES);
    let (client, server) = start(uri_of(dir.path()));

    let value = hover_markdown(
        &client,
        10,
        file,
        pos_in(CONTRACT_USES, "currentSpeed ==", 0, 1),
    );
    assert!(value.contains("signal Controls.currentSpeed"), "{value}");
    assert!(value.contains("The current speed."), "{value}");

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on the member of an enum access in a `require` clause, bare
/// (`Gear.PARK`) or qualified (`demo.Gear.DRIVE`), shows the enum value's
/// hover; hover on the parameter at the head of a comparison does not take
/// the enum value.
#[test]
fn hover_on_an_enum_value_used_in_a_contract() {
    let dir = TempDir::new("doc-use-enum");
    let file = write_demo_file(&dir, "demo.ridl", CONTRACT_USES);
    let (client, server) = start(uri_of(dir.path()));

    let value = hover_markdown(
        &client,
        10,
        file.clone(),
        pos_in(CONTRACT_USES, "Gear.PARK ||", 0, 6),
    );
    assert!(value.contains("demo.Gear.PARK = 1"), "{value}");
    assert!(value.contains("Parked."), "{value}");

    let value = hover_markdown(
        &client,
        11,
        file,
        pos_in(CONTRACT_USES, "demo.Gear.DRIVE", 0, 11),
    );
    assert!(value.contains("demo.Gear.DRIVE = 2"), "{value}");
    assert!(value.contains("Driving."), "{value}");

    shut_down(&client, 12);
    server.join().expect("thread joins").expect("clean exit");
}

/// A doc link to an interaction whose name a parameter of an earlier
/// interaction also spells points at the interaction, not the parameter.
#[test]
fn a_doc_link_to_a_member_skips_a_parameter_of_the_same_name() {
    let dir = TempDir::new("doc-link-member");
    let text = "package demo\n\
/// See [I.mode].\n\
interface I {\n\
\x20 command set(mode: Mode) @[..50ms]\n\
\x20 query mode(): Mode @[..50ms]\n\
}\n\
/// A mode.\n\
type Mode : integer [0..3]\n";
    let file = write_demo_file(&dir, "demo.ridl", text);
    let (client, server) = start(uri_of(dir.path()));

    let value = hover_markdown(&client, 10, file.clone(), pos_in(text, "I {", 0, 0));
    let line = find_pos(text, "query mode", 0).line + 1;
    let expected = format!("See [I.mode]({}#L{line}).", file.as_str());
    assert!(
        value.contains(&expected),
        "expected `{expected}` in: {value}"
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

// --- doc links in the editor (ADR-0026) -----------------------------------

/// The vocabulary of the doc-links fixture: `Speed`, `Gear`, and a struct
/// whose docs link to both — one link after multibyte text (Review Focus 3).
const LINK_VOCAB: &str = "package veh.common\n\
\n\
/// Vehicle speed over ground.\n\
type Speed : km/h [0.0..250.0 step 0.5]\n\
\n\
/// A gear selector position.\n\
enum Gear {\n\
\x20 /// Parked.\n\
\x20 PARK = 1\n\
\x20 /// Driving forward.\n\
\x20 DRIVE = 2\n\
}\n\
\n\
/// One motion sample: the [Speed] and the [Gear.PARK] case.\n\
/// @see Gear\n\
struct Motion {\n\
\x20 /// Gr\u{f6}\u{df}e: [Speed]\n\
\x20 speed: Speed\n\
\x20 gear: Gear\n\
}\n";

/// The sibling member of the doc-links fixture: its docs link to the
/// vocabulary's declarations through an import, qualified, and with `@see`.
const LINK_APP: &str = "package veh.adas\n\
\n\
import veh.common.Speed\n\
\n\
/// Cruise control over [Speed] and [veh.common.Gear].\n\
/// @see veh.common.Gear.DRIVE\n\
interface CruiseControl {\n\
\x20 /// The target [`Speed`].\n\
\x20 signal target : Speed @[100ms..1s]\n\
}\n";

/// Writes the doc-links fixture as a two-member workspace and returns the
/// `(vocabulary, app)` file URIs.
fn write_link_workspace(dir: &TempDir) -> (lt::Uri, lt::Uri) {
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"veh-common\", \"adas\"]\n",
    );
    for (member, package) in [("veh-common", "veh.common"), ("adas", "veh.adas")] {
        std::fs::create_dir_all(dir.path().join(member)).expect("create the member directory");
        dir.write(
            &format!("{member}/ridl.toml"),
            &format!("[package]\nname = \"{package}\"\nversion = \"1.0.0\"\n"),
        );
    }
    let vocab = dir.write("veh-common/lib.typl", LINK_VOCAB);
    let app = dir.write("adas/adas.ridl", LINK_APP);
    (uri_of(&vocab), uri_of(&app))
}

/// The position right after the `occurrence`-th match of `needle`.
fn pos_after(text: &str, needle: &str, occurrence: usize) -> lt::Position {
    pos_in(
        text,
        needle,
        occurrence,
        needle.encode_utf16().count() as u32,
    )
}

/// Completion after `[` in a doc comment lists the names the doc-link
/// resolver can reach: a local declaration, an imported one, and the
/// workspace packages; after a package path, that package's public names.
#[test]
fn completion_after_bracket_in_a_doc_lists_reachable_names() {
    let dir = TempDir::new("doc-complete-bracket");
    let (_vocab, app) = write_link_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let text = "package veh.adas\n\
\n\
import veh.common.Speed\n\
\n\
/// See [\n\
/// Or [veh.common.\n\
interface CruiseControl {\n\
\x20 signal target : Speed @[100ms..1s]\n\
}\n";
    did_open(&client, &app, text);

    let items = complete_at(&client, 10, app.clone(), pos_after(text, "See [", 0));
    let offered = labels(&items);
    assert!(
        offered.contains(&"CruiseControl"),
        "a local declaration: {offered:?}"
    );
    assert!(
        offered.contains(&"Speed"),
        "an imported declaration: {offered:?}"
    );
    assert!(
        offered.contains(&"veh.common"),
        "a workspace package: {offered:?}"
    );
    assert_eq!(
        kind_of(&items, "veh.common"),
        Some(lt::CompletionItemKind::MODULE),
        "a package is kind-annotated as a module",
    );

    let items = complete_at(&client, 12, app.clone(), pos_after(text, "[veh.common.", 0));
    let offered = labels(&items);
    assert_eq!(
        offered,
        vec!["Gear", "Motion", "Speed"],
        "the package's public declarations"
    );

    shut_down(&client, 13);
    server.join().expect("thread joins").expect("clean exit");
}

/// Completion after `.` in a doc link whose path names a declaration lists
/// that declaration's members: an enum's values, an interface's interactions.
#[test]
fn completion_after_dot_in_a_doc_link_lists_members() {
    let dir = TempDir::new("doc-complete-member");
    let (_vocab, app) = write_link_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let text = "package veh.adas\n\
\n\
import veh.common.Speed\n\
\n\
/// See [veh.common.Gear.\n\
/// Or [CruiseControl.\n\
interface CruiseControl {\n\
\x20 signal target : Speed @[100ms..1s]\n\
}\n";
    did_open(&client, &app, text);

    let items = complete_at(
        &client,
        10,
        app.clone(),
        pos_after(text, "[veh.common.Gear.", 0),
    );
    assert_eq!(labels(&items), vec!["DRIVE", "PARK"], "the enum's values");
    assert_eq!(
        kind_of(&items, "PARK"),
        Some(lt::CompletionItemKind::ENUM_MEMBER),
        "an enum value is kind-annotated as an enum member",
    );

    let items = complete_at(
        &client,
        12,
        app.clone(),
        pos_after(text, "[CruiseControl.", 0),
    );
    assert_eq!(
        labels(&items),
        vec!["target"],
        "the interface's interactions"
    );

    shut_down(&client, 13);
    server.join().expect("thread joins").expect("clean exit");
}

/// `@` at the start of a doc line completes exactly the four doc tags; an
/// `@` elsewhere in the prose completes nothing.
#[test]
fn completion_after_at_on_a_doc_line_lists_tags() {
    let dir = TempDir::new("doc-complete-tag");
    let (_vocab, app) = write_link_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let text = "package veh.adas\n\
\n\
import veh.common.Speed\n\
\n\
/// Cruise control.\n\
/// @\n\
/// @si\n\
/// mail me @\n\
interface CruiseControl {\n\
\x20 signal target : Speed @[100ms..1s]\n\
}\n";
    did_open(&client, &app, text);

    let items = complete_at(
        &client,
        11,
        app.clone(),
        pos(find_pos(text, "/// @\n", 0).line, 5),
    );
    assert_eq!(
        labels(&items),
        vec!["deprecated", "labels", "see", "since"],
        "exactly the four doc tags"
    );

    let items = complete_at(&client, 12, app.clone(), pos_after(text, "/// @si", 0));
    assert_eq!(
        labels(&items),
        vec!["deprecated", "labels", "see", "since"],
        "a partial tag still lists the four tags"
    );

    let items = complete_at(&client, 13, app.clone(), pos_after(text, "mail me @", 0));
    assert!(
        labels(&items).is_empty(),
        "an `@` inside the prose completes nothing: {:?}",
        labels(&items)
    );

    shut_down(&client, 14);
    server.join().expect("thread joins").expect("clean exit");
}

/// The location a goto-definition response carries.
fn scalar_location(response: Option<lt::GotoDefinitionResponse>) -> lt::Location {
    match response.expect("the position has a definition") {
        lt::GotoDefinitionResponse::Scalar(location) => location,
        other => panic!("expected a single location, got {other:?}"),
    }
}

/// Goto-definition on a qualified doc link lands on the declaration's name
/// in the other member; on a member link after multibyte text (Review
/// Focus 3) and on an `@see` target it lands on the named member.
#[test]
fn goto_definition_on_a_doc_link() {
    let dir = TempDir::new("doc-goto");
    let (vocab, app) = write_link_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    // `[veh.common.Gear]` in the app: the cursor on `Gear`.
    let location = scalar_location(definition_at(
        &client,
        10,
        app.clone(),
        pos_in(LINK_APP, "[veh.common.Gear]", 0, 13),
    ));
    assert_eq!(location.uri.as_str(), vocab.as_str());
    assert_eq!(location.range, range_of(LINK_VOCAB, "Gear", 0));

    // `Größe: [Speed]`: the request position is a UTF-16 column.
    let location = scalar_location(definition_at(
        &client,
        11,
        vocab.clone(),
        pos_in(LINK_VOCAB, "Gr\u{f6}\u{df}e: [Speed]", 0, 9),
    ));
    assert_eq!(location.uri.as_str(), vocab.as_str());
    assert_eq!(location.range, range_of(LINK_VOCAB, "Speed", 0));

    // `@see veh.common.Gear.DRIVE` in the app lands on the value `DRIVE`.
    let location = scalar_location(definition_at(
        &client,
        12,
        app.clone(),
        pos_in(LINK_APP, "@see veh.common.Gear.DRIVE", 0, 22),
    ));
    assert_eq!(location.uri.as_str(), vocab.as_str());
    assert_eq!(location.range, range_of(LINK_VOCAB, "DRIVE", 0));

    shut_down(&client, 13);
    server.join().expect("thread joins").expect("clean exit");
}

/// Find-references on `Speed` includes every doc link that resolves to it,
/// in both members, at the UTF-16 column of the name (Review Focus 3); a
/// references request started from a doc link gives the same answer.
#[test]
fn references_include_doc_links() {
    let dir = TempDir::new("doc-references");
    let (vocab, app) = write_link_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let expected = [
        (vocab.clone(), range_of(LINK_VOCAB, "Speed", 1)), // `[Speed]` in Motion's doc
        (vocab.clone(), range_of(LINK_VOCAB, "Speed", 2)), // `Größe: [Speed]`
        (vocab.clone(), range_of(LINK_VOCAB, "Speed", 3)), // `speed: Speed`
        (app.clone(), range_of(LINK_APP, "Speed", 1)),     // `[Speed]`
        (app.clone(), range_of(LINK_APP, "Speed", 2)),     // `` [`Speed`] ``
        (app.clone(), range_of(LINK_APP, "Speed", 3)),     // `target : Speed`
    ];
    let as_pairs = |locations: Vec<lt::Location>| -> Vec<(String, lt::Range)> {
        let mut pairs: Vec<_> = locations
            .into_iter()
            .map(|location| (location.uri.as_str().to_string(), location.range))
            .collect();
        pairs.sort_by(|a, b| {
            a.0.cmp(&b.0).then(
                (a.1.start.line, a.1.start.character).cmp(&(b.1.start.line, b.1.start.character)),
            )
        });
        pairs
    };
    let mut want: Vec<(String, lt::Range)> = expected
        .iter()
        .map(|(uri, range)| (uri.as_str().to_string(), *range))
        .collect();
    want.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then((a.1.start.line, a.1.start.character).cmp(&(b.1.start.line, b.1.start.character)))
    });

    // From the declaration.
    let found = references_at(
        &client,
        10,
        vocab.clone(),
        pos_in(LINK_VOCAB, "type Speed", 0, 6),
        false,
    )
    .expect("references are found");
    assert_eq!(as_pairs(found), want, "from the declaration");

    // From a doc link.
    let found = references_at(
        &client,
        11,
        app.clone(),
        pos_in(LINK_APP, "[`Speed`]", 0, 3),
        false,
    )
    .expect("references are found from a doc link");
    assert_eq!(as_pairs(found), want, "from a doc link");

    shut_down(&client, 12);
    server.join().expect("thread joins").expect("clean exit");
}

/// Renaming `Speed` rewrites its doc links along with its declaration and
/// references, and a rename may start from a doc link.
#[test]
fn rename_updates_doc_links() {
    let dir = TempDir::new("doc-rename");
    let (vocab, app) = write_link_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    // prepareRename on a doc link reports the name span inside the link.
    let prepared = prepare_rename_at(
        &client,
        9,
        vocab.clone(),
        pos_in(LINK_VOCAB, "[Speed]", 0, 3),
    );
    assert_eq!(
        prepared,
        Some(lt::PrepareRenameResponse::Range(range_of(
            LINK_VOCAB, "Speed", 1
        ))),
        "the doc link's name span"
    );

    let edit = rename_at(
        &client,
        10,
        vocab.clone(),
        pos_in(LINK_VOCAB, "[Speed]", 0, 3),
        "Velocity",
    );

    let vocab_edits: Vec<lt::Range> = edits_for(&edit, &vocab)
        .into_iter()
        .map(|e| e.range)
        .collect();
    assert_eq!(
        vocab_edits,
        vec![
            range_of(LINK_VOCAB, "Speed", 0), // the declaration
            range_of(LINK_VOCAB, "Speed", 1), // `[Speed]`
            range_of(LINK_VOCAB, "Speed", 2), // `Größe: [Speed]`
            range_of(LINK_VOCAB, "Speed", 3), // `speed: Speed`
        ],
        "the vocabulary's edits"
    );
    let app_edits: Vec<lt::Range> = edits_for(&edit, &app)
        .into_iter()
        .map(|e| e.range)
        .collect();
    assert_eq!(
        app_edits,
        vec![
            range_of(LINK_APP, "Speed", 0), // the import line
            range_of(LINK_APP, "Speed", 1), // `[Speed]`
            range_of(LINK_APP, "Speed", 2), // `` [`Speed`] ``
            range_of(LINK_APP, "Speed", 3), // `target : Speed`
        ],
        "the app's edits"
    );
    assert!(
        edits_for(&edit, &vocab)
            .iter()
            .chain(edits_for(&edit, &app).iter())
            .all(|e| e.new_text == "Velocity"),
        "every edit inserts the new name"
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Renaming `Gear` from its declaration rewrites the `Gear` segment — and
/// only that segment — of the qualified link and the `@see` target in the
/// sibling member, and of the member link `[Gear.PARK]` (Review Focus 5).
#[test]
fn rename_updates_a_doc_link_in_a_sibling_member() {
    let dir = TempDir::new("doc-rename-sibling");
    let (vocab, app) = write_link_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let edit = rename_at(
        &client,
        10,
        vocab.clone(),
        pos_in(LINK_VOCAB, "enum Gear", 0, 6),
        "Selector",
    );

    let app_edits: Vec<lt::Range> = edits_for(&edit, &app)
        .into_iter()
        .map(|e| e.range)
        .collect();
    assert_eq!(
        app_edits,
        vec![
            range_of(LINK_APP, "Gear", 0), // `[veh.common.Gear]`
            range_of(LINK_APP, "Gear", 1), // `@see veh.common.Gear.DRIVE`
        ],
        "the sibling member's doc links, the `Gear` segment only"
    );

    let vocab_edits: Vec<lt::Range> = edits_for(&edit, &vocab)
        .into_iter()
        .map(|e| e.range)
        .collect();
    assert_eq!(
        vocab_edits,
        vec![
            range_of(LINK_VOCAB, "Gear", 0), // the declaration
            range_of(LINK_VOCAB, "Gear", 1), // `[Gear.PARK]`
            range_of(LINK_VOCAB, "Gear", 2), // `@see Gear`
            range_of(LINK_VOCAB, "Gear", 3), // `gear: Gear`
        ],
        "the vocabulary's edits"
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// A doc link written with an import alias (`[Velocity]` for
/// `import veh.common.Speed as Velocity`) resolves to the aliased
/// declaration, and a rename of that declaration leaves the link as written,
/// as it leaves a type reference through the alias: rewriting it would name
/// a declaration the file does not import.
#[test]
fn rename_leaves_an_aliased_doc_link_intact() {
    let dir = TempDir::new("doc-rename-alias");
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"veh-common\", \"app\"]\n",
    );
    std::fs::create_dir_all(dir.path().join("veh-common")).expect("create veh-common");
    std::fs::create_dir_all(dir.path().join("app")).expect("create app");
    dir.write(
        "veh-common/ridl.toml",
        "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n",
    );
    let veh = dir.write(
        "veh-common/lib.typl",
        "package veh.common\n/// A speed.\ntype Speed: km/h\n",
    );
    dir.write(
        "app/ridl.toml",
        "[package]\nname = \"app\"\nversion = \"1.0.0\"\n",
    );
    let app_text = "package app\n\
                    import veh.common.Speed as Velocity\n\
                    /// The cabin, keyed by its [Velocity].\n\
                    /// @see Velocity\n\
                    struct Cabin { primary: Velocity }\n";
    let app = dir.write("app/lib.typl", app_text);
    let veh_uri = uri_of(&veh);
    let app_uri = uri_of(&app);
    let (client, server) = start(uri_of(dir.path()));

    // The aliased link resolves: it is a reference of `Speed`.
    let found =
        references_at(&client, 9, veh_uri.clone(), pos(2, 6), false).expect("references are found");
    assert!(
        found.iter().any(|location| location.uri == app_uri
            && location.range == range_of(app_text, "Velocity", 1)),
        "the `[Velocity]` link is a reference of `Speed`: {found:?}"
    );

    let edit = rename_at(&client, 10, veh_uri.clone(), pos(2, 6), "Rapidity");

    let veh_edits = edits_for(&edit, &veh_uri);
    assert_eq!(veh_edits.len(), 1, "the declaration only: {veh_edits:?}");

    // In app, only the import line's imported-name segment is rewritten; the
    // doc link, the `@see` target and the type reference keep the alias.
    let app_edits = edits_for(&edit, &app_uri);
    assert_eq!(
        app_edits.iter().map(|edit| edit.range).collect::<Vec<_>>(),
        vec![range_of(app_text, "Speed", 0)],
        "only the import segment: {app_edits:?}"
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Two packages each declare a `Level` and link to their own with `[Level]`.
/// The references and the rename of one package's `Level` stop at that
/// package: the other package's link resolves to a different declaration
/// of the same name.
#[test]
fn doc_link_references_and_rename_stay_in_the_declaring_package() {
    let dir = TempDir::new("doc-link-same-name");
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"veh-common\", \"adas\"]\n",
    );
    for (member, package) in [("veh-common", "veh.common"), ("adas", "veh.adas")] {
        std::fs::create_dir_all(dir.path().join(member)).expect("create the member directory");
        dir.write(
            &format!("{member}/ridl.toml"),
            &format!("[package]\nname = \"{package}\"\nversion = \"1.0.0\"\n"),
        );
    }
    let vocab_text = "package veh.common\n\
                      /// A level.\n\
                      type Level: integer [0..3]\n\
                      /// A pose, with its [Level].\n\
                      struct Pose { level: Level }\n";
    let adas_text = "package veh.adas\n\
                     /// A level of the driver assistance.\n\
                     type Level: integer [0..5]\n\
                     /// A profile, with its [Level].\n\
                     struct Profile { level: Level }\n";
    let vocab = uri_of(&dir.write("veh-common/lib.typl", vocab_text));
    let adas = uri_of(&dir.write("adas/adas.typl", adas_text));
    let (client, server) = start(uri_of(dir.path()));

    let found = references_at(
        &client,
        9,
        vocab.clone(),
        pos_in(vocab_text, "type Level", 0, 5),
        false,
    )
    .expect("references are found");
    let mut pairs: Vec<(String, lt::Range)> = found
        .into_iter()
        .map(|location| (location.uri.as_str().to_string(), location.range))
        .collect();
    pairs.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then((a.1.start.line, a.1.start.character).cmp(&(b.1.start.line, b.1.start.character)))
    });
    assert_eq!(
        pairs,
        vec![
            (vocab.as_str().to_string(), range_of(vocab_text, "Level", 1)), // `[Level]`
            (vocab.as_str().to_string(), range_of(vocab_text, "Level", 2)), // `level: Level`
        ],
        "the references stay in veh.common"
    );

    let edit = rename_at(
        &client,
        10,
        vocab.clone(),
        pos_in(vocab_text, "type Level", 0, 5),
        "Grade",
    );
    assert_eq!(
        edits_for(&edit, &vocab)
            .iter()
            .map(|edit| edit.range)
            .collect::<Vec<_>>(),
        vec![
            range_of(vocab_text, "Level", 0), // the declaration
            range_of(vocab_text, "Level", 1), // `[Level]`
            range_of(vocab_text, "Level", 2), // `level: Level`
        ],
        "the vocabulary's edits"
    );
    assert_eq!(
        edits_for(&edit, &adas),
        Vec::<lt::TextEdit>::new(),
        "no edit touches veh.adas"
    );

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on a doc link shows the target's hover — a declaration's for a
/// declaration link, a member's for an `@see` member target — anchored to
/// the link's span.
#[test]
fn hover_on_a_doc_link_shows_the_target() {
    let dir = TempDir::new("doc-hover-link");
    let (_vocab, app) = write_link_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let hover = hover_at(
        &client,
        10,
        app.clone(),
        pos_in(LINK_APP, "[veh.common.Gear]", 0, 13),
    )
    .expect("a doc link has hover content");
    let value = match hover.contents {
        lt::HoverContents::Markup(markup) => markup.value,
        other => panic!("expected markdown hover, got {other:?}"),
    };
    assert!(
        value.contains("enum veh.common.Gear") && value.contains("A gear selector position."),
        "the target's hover: {value}"
    );
    assert_eq!(
        hover.range,
        Some(range_of(LINK_APP, "[veh.common.Gear]", 0)),
        "anchored to the whole link"
    );

    let value = hover_markdown(
        &client,
        11,
        app.clone(),
        pos_in(LINK_APP, "@see veh.common.Gear.DRIVE", 0, 22),
    );
    assert!(
        value.contains("Driving forward."),
        "the member's hover: {value}"
    );

    shut_down(&client, 12);
    server.join().expect("thread joins").expect("clean exit");
}

/// The server advertises `[` and `@` as completion trigger characters, so
/// a client asks for completion as soon as a doc link or a doc tag starts.
#[test]
fn completion_triggers_on_a_doc_link_and_a_doc_tag() {
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    let capabilities = initialize(&client, None);
    let triggers = capabilities
        .completion_provider
        .expect("completion is advertised")
        .trigger_characters
        .expect("trigger characters are advertised");
    for trigger in ["[", "@", "."] {
        assert!(
            triggers.iter().any(|t| t == trigger),
            "`{trigger}` is a trigger character: {triggers:?}"
        );
    }
    shut_down(&client, 1);
    server.join().expect("thread joins").expect("clean exit");
}

/// An rsdl declaration is a doc carrier too (ADR-0026 decision 1): a doc link in an
/// `.rsdl` file navigates, hovers, completes and is renamed like one in a
/// typl or ridl file.
#[test]
fn doc_links_work_in_an_rsdl_file() {
    let dir = TempDir::new("doc-link-rsdl");
    let (contracts, system) = write_rsdl_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));

    let text = "package veh.topology\n\
\n\
import veh.adas.LaneAssist\n\
\n\
/// Keeps the lane with [LaneAssist].\n\
/// See [\n\
component Lane { requires LaneAssist }\n\
\n\
/// The system.\n\
system Vehicle { Lane }\n";
    did_open(&client, &system, text);

    // Go-to-definition on the link lands on the interface's name.
    let location = scalar_location(definition_at(
        &client,
        10,
        system.clone(),
        pos_in(text, "[LaneAssist]", 0, 4),
    ));
    assert_eq!(location.uri.as_str(), contracts.as_str());
    assert_eq!(
        location.range,
        range_of(RSDL_CONTRACTS, "LaneAssist", 0),
        "the interface declaration"
    );

    // Hover on the link shows the interface's hover, anchored to the link.
    let hover = hover_at(
        &client,
        11,
        system.clone(),
        pos_in(text, "[LaneAssist]", 0, 4),
    )
    .expect("a doc link in an rsdl file has hover content");
    let value = match hover.contents {
        lt::HoverContents::Markup(markup) => markup.value,
        other => panic!("expected markdown hover, got {other:?}"),
    };
    assert!(
        value.contains("interface veh.adas.LaneAssist"),
        "the target's hover: {value}"
    );
    assert_eq!(hover.range, Some(range_of(text, "[LaneAssist]", 0)));

    // Completion after `[` reaches the imported interface and the packages.
    let items = complete_at(&client, 12, system.clone(), pos_after(text, "See [", 0));
    let offered = labels(&items);
    assert!(
        offered.contains(&"LaneAssist") && offered.contains(&"veh.adas"),
        "reachable names in an rsdl doc: {offered:?}"
    );

    // Renaming the interface from its declaration rewrites the rsdl doc link.
    let edit = rename_at(
        &client,
        13,
        contracts.clone(),
        pos_in(RSDL_CONTRACTS, "interface LaneAssist", 0, 12),
        "LaneKeeping",
    );
    let system_edits: Vec<lt::Range> = edits_for(&edit, &system)
        .into_iter()
        .map(|e| e.range)
        .collect();
    assert_eq!(
        system_edits,
        vec![
            range_of(text, "LaneAssist", 0), // the import line
            range_of(text, "LaneAssist", 1), // the doc link
            range_of(text, "LaneAssist", 2), // `requires LaneAssist`
        ],
        "the rsdl buffer's edits"
    );

    shut_down(&client, 14);
    server.join().expect("thread joins").expect("clean exit");
}

/// `shutdown` then `exit` ends the session as `SessionEnd::Shutdown`, the one
/// outcome `ridl lsp` turns into exit code 0.
#[test]
fn shutdown_then_exit_ends_the_session_as_shutdown() {
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);
    shut_down(&client, 2);
    let end = server.join().expect("thread joins").expect("clean exit");
    assert_eq!(end, ridl_lsp::server::SessionEnd::Shutdown);
}

/// `exit` with no `shutdown` before it ends the session without a shutdown.
#[test]
fn exit_without_shutdown_ends_the_session_without_shutdown() {
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);
    notify::<lt::notification::Exit>(&client, ());
    let end = server.join().expect("thread joins").expect("no error");
    assert_eq!(end, ridl_lsp::server::SessionEnd::WithoutShutdown);
}

/// A closed connection with no `shutdown` ends the session without a
/// shutdown.
#[test]
fn a_closed_connection_ends_the_session_without_shutdown() {
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);
    drop(client);
    let end = server.join().expect("thread joins").expect("no error");
    assert_eq!(end, ridl_lsp::server::SessionEnd::WithoutShutdown);
}

// ==========================================================================
// The size pass (ADR-0030): RIDL-151, RIDL-152, RIDL-157 and MANI-022
// ==========================================================================

/// A signal whose payload is a string of `chars` characters. The payload is
/// above 3,840 bytes in FlatBuffers for 946 characters or more.
fn size_source(chars: u32) -> String {
    format!(
        "package demo\ntype Payload: string [0..{chars}]\n\
         interface I {{\n  signal s: Payload @[10ms..100ms]\n}}\n"
    )
}

/// Writes a one-package unit whose manifest ends with `extra`, and returns
/// the URIs of its manifest and of its source file.
fn write_size_unit(dir: &TempDir, extra: &str, source: &str) -> (lt::Uri, lt::Uri) {
    let manifest = dir.write(
        "ridl.toml",
        &format!("[package]\nname = \"demo\"\nversion = \"1.0.0\"\n{extra}"),
    );
    let file = dir.write("m.ridl", source);
    (uri_of(&manifest), uri_of(&file))
}

/// The diagnostics whose code is one the size pass raises.
fn size_diagnostics(diagnostics: &[lt::Diagnostic]) -> Vec<&lt::Diagnostic> {
    diagnostics
        .iter()
        .filter(|diagnostic| {
            matches!(
                &diagnostic.code,
                Some(lt::NumberOrString::String(code))
                    if matches!(code.as_str(), "RIDL-151" | "RIDL-152" | "RIDL-157" | "MANI-022")
            )
        })
        .collect()
}

#[test]
fn a_payload_above_its_default_ceiling_publishes_ridl_157_until_the_buffer_shrinks_it() {
    let dir = TempDir::new("size-157");
    let (_manifest, file) = write_size_unit(&dir, "", &size_source(1000));
    let (client, server) = start(uri_of(dir.path()));

    let initial = next_publish(&client, &file);
    let found = size_diagnostics(&initial.diagnostics);
    assert_eq!(codes(&initial.diagnostics), vec!["RIDL-157"]);
    assert_eq!(found[0].severity, Some(lt::DiagnosticSeverity::ERROR));

    did_open(&client, &file, &size_source(100));
    let shrunk = next_publish(&client, &file);
    assert!(
        size_diagnostics(&shrunk.diagnostics).is_empty(),
        "a smaller bound clears the error: {:?}",
        shrunk.diagnostics,
    );

    did_open(&client, &file, &size_source(1000));
    let grown = next_publish(&client, &file);
    assert_eq!(codes(&grown.diagnostics), vec!["RIDL-157"]);

    shut_down(&client, 2);
    server.join().expect("thread joins").expect("clean exit");
}

#[test]
fn the_size_pass_measures_the_encodings_of_the_backend_tables() {
    let dir = TempDir::new("size-proto3");
    // 950 characters fit in proto3 (up to 959) and not in FlatBuffers (up to
    // 945); 960 characters do not fit in proto3.
    let (_manifest, file) = write_size_unit(
        &dir,
        "[backend.rust]\nencodings = [\"proto3\"]\n",
        &size_source(950),
    );
    let (client, server) = start(uri_of(dir.path()));

    let fits = next_publish(&client, &file);
    assert!(
        size_diagnostics(&fits.diagnostics).is_empty(),
        "{:?}",
        fits.diagnostics,
    );

    did_open(&client, &file, &size_source(960));
    let above = next_publish(&client, &file);
    let found = size_diagnostics(&above.diagnostics);
    assert_eq!(codes(&above.diagnostics), vec!["RIDL-157"]);
    assert!(
        found[0].message.contains("in proto3"),
        "{}",
        found[0].message
    );

    shut_down(&client, 2);
    server.join().expect("thread joins").expect("clean exit");
}

#[test]
fn a_standalone_overlay_is_sized_under_flatbuffers() {
    let file_uri = path_to_uri("/ridl-lsp-nowhere/sized.ridl").expect("an absolute synthetic path");
    let (server_side, client) = Connection::memory();
    let server = std::thread::spawn(move || ridl_lsp::server::run(server_side));
    initialize(&client, None);

    did_open(&client, &file_uri, &size_source(1000));
    let opened = next_publish(&client, &file_uri);
    assert_eq!(codes(&opened.diagnostics), vec!["RIDL-157"]);

    did_open(&client, &file_uri, &size_source(100));
    let shrunk = next_publish(&client, &file_uri);
    assert!(
        size_diagnostics(&shrunk.diagnostics).is_empty(),
        "{:?}",
        shrunk.diagnostics,
    );

    shut_down(&client, 2);
    server.join().expect("thread joins").expect("clean exit");
}

#[test]
fn a_limits_entry_publishes_ridl_151_on_the_source_and_ridl_152_on_the_manifest() {
    let dir = TempDir::new("size-151");
    let extra = "[limits.interaction]\n\"I.s\" = 100\n\"I.nope\" = 100\n";
    let (manifest, file) = write_size_unit(&dir, extra, &size_source(100));
    let (client, server) = start(uri_of(dir.path()));

    let source = next_publish(&client, &file);
    assert_eq!(codes(&source.diagnostics), vec!["RIDL-151"]);
    let table = next_publish(&client, &manifest);
    assert_eq!(codes(&table.diagnostics), vec!["RIDL-152"]);
    let text = std::fs::read_to_string(dir.path().join("ridl.toml")).expect("read the manifest");
    assert_eq!(table.diagnostics[0].range, range_of(&text, "\"I.nope\"", 0));

    shut_down(&client, 2);
    server.join().expect("thread joins").expect("clean exit");
}

#[test]
fn a_raise_above_65280_on_a_signal_publishes_mani_022_on_the_manifest() {
    let dir = TempDir::new("size-mani-022");
    let (manifest, _file) = write_size_unit(
        &dir,
        "[limits.interaction]\n\"I.s\" = 65281\n",
        &size_source(100),
    );
    let (client, server) = start(uri_of(dir.path()));

    let table = next_publish(&client, &manifest);
    assert_eq!(codes(&table.diagnostics), vec!["MANI-022"]);
    assert_eq!(
        table.diagnostics[0].severity,
        Some(lt::DiagnosticSeverity::ERROR)
    );

    shut_down(&client, 2);
    server.join().expect("thread joins").expect("clean exit");
}

#[test]
fn a_raise_to_16129_on_a_signal_applies_and_publishes_ridl_151_against_it() {
    let dir = TempDir::new("size-raise-16129");
    let (_manifest, file) = write_size_unit(
        &dir,
        "[limits.interaction]\n\"I.s\" = 16129\n",
        &size_source(4100),
    );
    let (client, server) = start(uri_of(dir.path()));

    let source = next_publish(&client, &file);
    let sizes: Vec<_> = source
        .diagnostics
        .iter()
        .filter(
            |d| matches!(&d.code, Some(lt::NumberOrString::String(c)) if c.starts_with("RIDL-15")),
        )
        .collect();
    assert_eq!(sizes.len(), 1, "{:?}", source.diagnostics);
    assert!(sizes[0].message.contains("limit is 16129"));

    shut_down(&client, 2);
    server.join().expect("thread joins").expect("clean exit");
}

#[test]
fn a_broken_standalone_overlay_does_not_silence_the_size_pass_of_the_workspace() {
    let dir = TempDir::new("size-isolated-workspace");
    let (_manifest, file) = write_size_unit(&dir, "", &size_source(1000));
    let (client, server) = start(uri_of(dir.path()));
    let initial = next_publish(&client, &file);
    assert_eq!(codes(&initial.diagnostics), vec!["RIDL-157"]);

    let broken = path_to_uri("/ridl-lsp-nowhere/broken.ridl").expect("an absolute synthetic path");
    did_open(&client, &broken, "package other\ntype T: Nope\n");
    let after = next_publish(&client, &file);
    assert_eq!(codes(&after.diagnostics), vec!["RIDL-157"]);

    shut_down(&client, 2);
    server.join().expect("thread joins").expect("clean exit");
}

#[test]
fn a_blocking_workspace_error_does_not_silence_the_size_pass_of_an_overlay() {
    let dir = TempDir::new("size-isolated-overlay");
    let (_manifest, file) = write_size_unit(&dir, "", "package demo\ntype T: Nope\n");
    let (client, server) = start(uri_of(dir.path()));
    let _ = next_publish(&client, &file);

    let sized = path_to_uri("/ridl-lsp-nowhere/sized.ridl").expect("an absolute synthetic path");
    did_open(&client, &sized, &size_source(1000));
    let opened = next_publish(&client, &sized);
    assert_eq!(codes(&opened.diagnostics), vec!["RIDL-157"]);

    shut_down(&client, 2);
    server.join().expect("thread joins").expect("clean exit");
}

#[test]
fn a_manifest_error_skips_the_size_pass_of_the_packages_beneath_it() {
    let dir = TempDir::new("size-manifest-error");
    let (manifest, file) = write_size_unit(
        &dir,
        "[limits.interaction]\n\"I.s\" = \"big\"\n",
        &size_source(1000),
    );
    let (client, server) = start(uri_of(dir.path()));
    let table = next_publish(&client, &manifest);
    assert_eq!(codes(&table.diagnostics), vec!["MANI-015"]);

    // An edit of the source republishes it; the manifest error still skips
    // the package, as `ridl check` does.
    did_open(&client, &file, &size_source(1001));
    let source = next_publish(&client, &file);
    assert!(
        size_diagnostics(&source.diagnostics).is_empty(),
        "{:?}",
        source.diagnostics,
    );

    shut_down(&client, 2);
    server.join().expect("thread joins").expect("clean exit");
}

/// A load-time error with no file, such as a remote import with no
/// `ridl.lock` entry (MANI-103 under the server's frozen load), blocks every
/// package of `ridl check`, so the server runs no size pass while it stands:
/// the oversized signal draws no RIDL-157.
///
/// Mutation: drop the detached error from the errors the size pass reads.
#[test]
fn a_detached_loader_error_skips_the_size_pass_as_ridl_check_does() {
    let dir = TempDir::new("size-detached-error");
    let (_manifest, file) = write_size_unit(
        &dir,
        "[imports]\n\"other.dep\" = \"https://registry.example.com/other/dep@v1.0.0\"\n",
        &size_source(1000),
    );
    let (client, server) = start(uri_of(dir.path()));

    let initial = next_publish(&client, &file);
    assert!(
        size_diagnostics(&initial.diagnostics).is_empty(),
        "{:?}",
        initial.diagnostics,
    );
    // An edit of the source does not clear an error that no file carries.
    did_open(&client, &file, &size_source(1001));
    let edited = next_publish(&client, &file);
    assert!(
        size_diagnostics(&edited.diagnostics).is_empty(),
        "{:?}",
        edited.diagnostics,
    );

    shut_down(&client, 2);
    server.join().expect("thread joins").expect("clean exit");
}

/// A load-time error carried by a source file (TYPL-002, the package name
/// does not mirror the directory) skips the size pass of its package until
/// that file is edited: the loader's finding described the loaded text, so an
/// edit drops it, and the size pass runs over the new text.
#[test]
fn an_edit_of_the_file_that_carries_a_loader_error_lets_the_size_pass_run() {
    let dir = TempDir::new("size-law-error");
    let misnamed = size_source(1000).replace("package demo", "package demo.sub");
    let (_manifest, file) = write_size_unit(&dir, "", &misnamed);
    let (client, server) = start(uri_of(dir.path()));

    let initial = next_publish(&client, &file);
    assert!(
        codes(&initial.diagnostics).contains(&"TYPL-002"),
        "{:?}",
        initial.diagnostics
    );
    assert!(
        size_diagnostics(&initial.diagnostics).is_empty(),
        "{:?}",
        initial.diagnostics,
    );

    did_open(&client, &file, &size_source(1000));
    let edited = next_publish(&client, &file);
    assert_eq!(codes(&edited.diagnostics), vec!["RIDL-157"]);

    shut_down(&client, 2);
    server.join().expect("thread joins").expect("clean exit");
}

const SERVICE_NAMES: &str = "package veh.adas\n\
type Level: integer\n\
interface CruiseControl { signal level: Level @1s }\n\
service AdaptiveCruise: CruiseControl\n\
service LaneKeeping: CruiseControl\n\
service Inline { signal level: Level @1s }\n\
/// See [AdaptiveCruise.level] and [Inline.level].\n\
type Reading: integer\n";
const SERVICE_USES: &str = "package veh.topology\n\
import veh.adas.AdaptiveCruise\n\
import veh.adas.Inline as FaultAccess\n\
/// See [AdaptiveCruise] and [veh.adas.AdaptiveCruise.level].\n\
component Provider { offers AdaptiveCruise }\n\
component Consumer { requires FaultAccess }\n\
system Vehicle { Provider, Consumer, FaultAccess }\n\
distribution Group { FaultAccess }\n\
deployment Production for Vehicle { machine Host { FaultAccess } }\n";

fn write_service_workspace(dir: &TempDir) -> (lt::Uri, lt::Uri) {
    let (contracts, system) = write_rsdl_workspace(dir);
    dir.write("adas/adas.ridl", SERVICE_NAMES);
    dir.write("topology/system.rsdl", SERVICE_USES);
    (contracts, system)
}

#[test]
fn service_declaration_supports_definition_references_and_prepare_rename() {
    let dir = TempDir::new("service-declaration");
    let (contracts, system) = write_service_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));
    let cursor = find_pos(SERVICE_NAMES, "AdaptiveCruise", 0);
    let location = scalar_location(definition_at(&client, 10, contracts.clone(), cursor));
    assert_eq!(location.uri, contracts);
    assert_eq!(location.range, range_of(SERVICE_NAMES, "AdaptiveCruise", 0));
    assert_eq!(
        prepare_rename_at(&client, 11, contracts.clone(), cursor),
        Some(lt::PrepareRenameResponse::Range(location.range))
    );
    let refs = references_at(&client, 12, contracts.clone(), cursor, true).unwrap();
    assert!(refs.contains(&location));
    assert!(
        refs.iter()
            .any(|r| r.uri == system && r.range == range_of(SERVICE_USES, "AdaptiveCruise", 3)),
        "{refs:?}"
    );
    shut_down(&client, 13);
    server.join().unwrap().unwrap();
}

#[test]
fn service_doc_member_definition_finds_listed_and_inline_interactions() {
    let dir = TempDir::new("service-member-definition");
    let (contracts, _) = write_service_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));
    for (id, link, occurrence) in [(10, "[AdaptiveCruise.level]", 0), (11, "[Inline.level]", 1)] {
        let location = scalar_location(definition_at(
            &client,
            id,
            contracts.clone(),
            pos_in(SERVICE_NAMES, link, 0, 2),
        ));
        assert_eq!(location.uri, contracts);
        assert_eq!(location.range, range_of(SERVICE_NAMES, "level", occurrence));
    }
    shut_down(&client, 12);
    server.join().unwrap().unwrap();
}

#[test]
fn rename_of_a_service_rewrites_the_declaration_imports_offers_and_doc_links() {
    let dir = TempDir::new("service-rename");
    let (contracts, system) = write_service_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));
    let expected_contracts = [0, 1].map(|n| range_of(SERVICE_NAMES, "AdaptiveCruise", n));
    let expected_system = [0, 1, 2, 3].map(|n| range_of(SERVICE_USES, "AdaptiveCruise", n));
    for (id, uri, cursor) in [
        (
            10,
            system.clone(),
            pos_in(SERVICE_USES, "offers AdaptiveCruise", 0, 9),
        ),
        (
            11,
            contracts.clone(),
            find_pos(SERVICE_NAMES, "AdaptiveCruise", 0),
        ),
        (
            12,
            system.clone(),
            pos_in(SERVICE_USES, "import veh.adas.AdaptiveCruise", 0, 18),
        ),
        (
            13,
            system.clone(),
            pos_in(SERVICE_USES, "[AdaptiveCruise]", 0, 2),
        ),
    ] {
        assert!(prepare_rename_at(&client, id + 20, uri.clone(), cursor).is_some());
        let edit = rename_at(&client, id, uri, cursor, "Cruising");
        for (file, expected) in [
            (&contracts, expected_contracts.as_slice()),
            (&system, expected_system.as_slice()),
        ] {
            let edits = edits_for(&edit, file);
            assert_eq!(edits.len(), expected.len(), "{edits:?}");
            for expected in expected {
                assert!(
                    edits
                        .iter()
                        .any(|e| e.range == *expected && e.new_text == "Cruising"),
                    "{edits:?}"
                );
            }
        }
    }
    // An alias stays intact in requires, member and placement slots.
    for (id, needle) in [
        (50, "requires FaultAccess"),
        (51, "Consumer, FaultAccess"),
        (52, "Group { FaultAccess"),
        (53, "Host { FaultAccess"),
    ] {
        let cursor = pos_after(SERVICE_USES, needle, 0);
        let edit = rename_at(&client, id, system.clone(), cursor, "Diagnostics");
        let edits = edits_for(&edit, &system);
        assert_eq!(edits.len(), 1, "alias uses stay intact: {edits:?}");
        assert_eq!(edits[0].range, range_of(SERVICE_USES, "Inline", 0));
        assert!(
            edits_for(&edit, &contracts)
                .iter()
                .any(|e| e.range == range_of(SERVICE_NAMES, "Inline", 0))
        );
    }
    shut_down(&client, 60);
    server.join().unwrap().unwrap();
}

#[test]
fn completion_after_offers_lists_services_in_scope_bare_and_qualified() {
    let dir = TempDir::new("service-completion");
    let (_, system) = write_service_workspace(&dir);
    let text = "package veh.adas\ncomponent Local { offers  }\n";
    let local = uri_of(&dir.write("adas/local.rsdl", text));
    let (client, server) = start(uri_of(dir.path()));
    for (id, prefix, expected) in [
        (
            10,
            "offers ",
            vec!["AdaptiveCruise", "FaultAccess", "veh.adas.LaneKeeping"],
        ),
        (
            11,
            "offers veh.adas.",
            vec![
                "veh.adas.AdaptiveCruise",
                "veh.adas.Inline",
                "veh.adas.LaneKeeping",
            ],
        ),
        (
            12,
            "requires ",
            vec!["FaultAccess", "veh.adas.CruiseControl"],
        ),
    ] {
        let text = format!("{SERVICE_USES}\ncomponent Extra {{ {prefix} }}\n");
        did_open(&client, &system, &text);
        let items = complete_at(
            &client,
            id,
            system.clone(),
            pos_after(
                &text,
                prefix,
                usize::from(prefix == "offers " || prefix == "requires "),
            ),
        );
        let got = labels(&items);
        for name in expected {
            assert!(got.contains(&name), "missing {name}: {got:?}");
        }
        if prefix == "requires " {
            assert!(!got.contains(&"AdaptiveCruise"));
        }
    }
    did_open(&client, &local, text);
    let items = complete_at(&client, 14, local, pos_after(text, "offers ", 0));
    let got = labels(&items);
    assert!(got.contains(&"AdaptiveCruise"), "{got:?}");
    // A service in scope by its bare name is not offered a second time under
    // its global name.
    assert!(!got.contains(&"veh.adas.AdaptiveCruise"), "{got:?}");
    shut_down(&client, 15);
    server.join().unwrap().unwrap();
}

#[test]
fn definition_on_an_offers_line_goes_to_the_service_declaration() {
    let dir = TempDir::new("service-offers-definition");
    let (contracts, system) = write_service_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));
    let location = scalar_location(definition_at(
        &client,
        10,
        system,
        pos_in(SERVICE_USES, "offers AdaptiveCruise", 0, 9),
    ));
    assert_eq!(location.uri, contracts);
    assert_eq!(location.range, range_of(SERVICE_NAMES, "AdaptiveCruise", 0));
    shut_down(&client, 11);
    server.join().unwrap().unwrap();
}

#[test]
fn hover_on_a_service_name_renders_its_global_name() {
    let dir = TempDir::new("service-hover-name");
    let (contracts, _) = write_service_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));
    let hover = hover_at(
        &client,
        10,
        contracts,
        find_pos(SERVICE_NAMES, "AdaptiveCruise", 0),
    )
    .unwrap();
    let lt::HoverContents::Markup(markup) = hover.contents else {
        panic!("markdown hover")
    };
    assert!(
        markup
            .value
            .contains("service veh.adas.AdaptiveCruise : CruiseControl"),
        "{}",
        markup.value
    );
    shut_down(&client, 11);
    server.join().unwrap().unwrap();
}

#[test]
fn the_old_match_keyword_offers_matches_as_a_quick_fix() {
    let dir = TempDir::new("old-match-quick-fix");
    dir.write(
        "ridl.toml",
        "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n",
    );
    let text = "package demo\n\n/// A.\ntype A: string [1..8 match /a/] = \"a\"\n";
    let file = uri_of(&dir.write("demo.typl", text));
    let (client, server) = start(uri_of(dir.path()));
    let published = next_publish(&client, &file);
    let [diagnostic] = published.diagnostics.as_slice() else {
        panic!("one diagnostic: {:?}", published.diagnostics);
    };
    assert_eq!(
        diagnostic.code,
        Some(lt::NumberOrString::String("TYPL-117".into()))
    );
    assert_eq!(diagnostic.severity, Some(lt::DiagnosticSeverity::WARNING));
    assert_eq!(diagnostic.range, range_of(text, "match", 0));
    let actions = code_actions_at(&client, 10, &file, diagnostic.range);
    let edit = single_edit(&actions[0], &file);
    assert_eq!(edit.range, diagnostic.range);
    assert_eq!(edit.new_text, "matches");
    shut_down(&client, 11);
    server.join().unwrap().unwrap();
}

#[test]
fn ridl_142_offers_the_suggested_name_as_a_quick_fix() {
    let dir = TempDir::new("service-quick-fix");
    dir.write(
        "ridl.toml",
        "[package]\nname = \"veh.body\"\nversion = \"1.0.0\"\n",
    );
    let text = "package veh.body\ninterface DoorControl {}\nservice veh.body.doors : DoorControl\n";
    let file = uri_of(&dir.write("body.ridl", text));
    let (client, server) = start(uri_of(dir.path()));
    let published = next_publish(&client, &file);
    let diagnostic = published
        .diagnostics
        .iter()
        .find(|d| d.code == Some(lt::NumberOrString::String("RIDL-142".into())))
        .expect("RIDL-142");
    assert_eq!(diagnostic.range, range_of(text, "veh.body.doors", 0));
    let actions = code_actions_at(&client, 10, &file, diagnostic.range);
    let action = actions
        .iter()
        .find(|a| a.title == "rename the service to `Doors`")
        .expect("the suggested name is a quick fix");
    assert_eq!(action.kind, Some(lt::CodeActionKind::QUICKFIX));
    let edit = single_edit(action, &file);
    assert_eq!(edit.range, diagnostic.range);
    assert_eq!(edit.new_text, "Doors");
    shut_down(&client, 11);
    server.join().unwrap().unwrap();
}

#[test]
fn service_rename_respects_rsdl_binding_and_namespace_collisions() {
    let dir = TempDir::new("service-rename-binding");
    let (contracts, system) = write_service_workspace(&dir);
    let text = SERVICE_USES
        .replace(
            "Provider, Consumer, FaultAccess",
            "Provider, Consumer, Inline",
        )
        .replace(
            "import veh.adas.Inline as FaultAccess",
            "import veh.adas.Inline as FaultAccess\nimport veh.adas.Inline\ncomponent Inline {}",
        );
    dir.write("topology/system.rsdl", &text);
    dir.write(
        "adas/local.rsdl",
        "package veh.adas\ncomponent Occupied {}\n",
    );
    let (client, server) = start(uri_of(dir.path()));
    let edit = rename_at(
        &client,
        10,
        contracts.clone(),
        find_pos(SERVICE_NAMES, "Inline", 0),
        "Diagnostics",
    );
    let edits = edits_for(&edit, &system);
    assert_eq!(
        edits.len(),
        2,
        "only the two imports, not the component member: {edits:?}"
    );
    for occurrence in [0, 1] {
        let range = range_of(&text, "Inline", occurrence);
        assert!(
            edits
                .iter()
                .any(|edit| edit.range == range && edit.new_text == "Diagnostics"),
            "import {occurrence} at {range:?}: {edits:?}"
        );
    }
    let declaration_edits = edits_for(&edit, &contracts);
    assert_eq!(declaration_edits.len(), 2, "{declaration_edits:?}");
    for occurrence in [0, 1] {
        let range = range_of(SERVICE_NAMES, "Inline", occurrence);
        assert!(
            declaration_edits
                .iter()
                .any(|edit| edit.range == range && edit.new_text == "Diagnostics"),
            "{range:?}: {declaration_edits:?}"
        );
    }
    for (id, new_name) in [(11, "Occupied"), (12, "Provider"), (13, "lowercase")] {
        let cursor = find_pos(SERVICE_NAMES, "AdaptiveCruise", 0);
        let result = rename_raw(&client, id, contracts.clone(), cursor, new_name);
        assert!(
            result.response_result.is_err(),
            "must refuse {new_name}: {result:?}"
        );
    }
    shut_down(&client, 14);
    server.join().unwrap().unwrap();
}

#[test]
fn service_member_definition_and_hover_follow_an_imported_interface() {
    let dir = TempDir::new("service-member-cross-package");
    let (contracts, system) = write_service_workspace(&dir);
    let text = "package veh.topology\nimport veh.adas.CruiseControl as Control\nservice Published: Control\n/// See [Published.level].\ntype Reading: integer\n";
    let other = uri_of(&dir.write("topology/other.ridl", text));
    let (client, server) = start(uri_of(dir.path()));
    let location = scalar_location(definition_at(
        &client,
        10,
        other.clone(),
        pos_in(text, "[Published.level]", 0, 12),
    ));
    assert_eq!(location.uri, contracts);
    assert_eq!(location.range, range_of(SERVICE_NAMES, "level", 0));
    let hover = hover_at(&client, 11, other, pos_in(text, "[Published.level]", 0, 12)).unwrap();
    let lt::HoverContents::Markup(markup) = hover.contents else {
        panic!("markdown hover")
    };
    assert!(
        markup.value.contains("signal CruiseControl.level : Level"),
        "{}",
        markup.value
    );
    let hover = hover_at(
        &client,
        12,
        system,
        pos_in(SERVICE_USES, "[AdaptiveCruise]", 0, 3),
    )
    .unwrap();
    let lt::HoverContents::Markup(markup) = hover.contents else {
        panic!("markdown hover")
    };
    assert!(
        markup
            .value
            .contains("service veh.adas.AdaptiveCruise : CruiseControl")
    );
    shut_down(&client, 13);
    server.join().unwrap().unwrap();
}

#[test]
fn service_completion_qualifies_imports_shadowed_by_rsdl_declarations() {
    let dir = TempDir::new("service-completion-shadow");
    let (_, system) = write_service_workspace(&dir);
    let text = "package veh.topology\nimport veh.adas.Inline\ncomponent Inline {}\ncomponent Consumer { offers  }\n";
    dir.write("topology/system.rsdl", text);
    let (client, server) = start(uri_of(dir.path()));
    for (id, slot) in [(10, "offers"), (11, "requires")] {
        let text = text.replace("offers", slot);
        did_open(&client, &system, &text);
        let items = complete_at(
            &client,
            id,
            system.clone(),
            pos_after(&text, &format!("{slot} "), 0),
        );
        let names = labels(&items);
        assert!(names.contains(&"veh.adas.Inline"), "{names:?}");
        assert!(!names.contains(&"Inline"), "{names:?}");
    }
    shut_down(&client, 12);
    server.join().unwrap().unwrap();
}

#[test]
fn service_rename_preserves_an_explicit_alias_equal_to_the_old_name() {
    let dir = TempDir::new("service-same-alias");
    let (contracts, system) = write_service_workspace(&dir);
    let text = SERVICE_USES.replace(
        "import veh.adas.AdaptiveCruise\n",
        "import veh.adas.AdaptiveCruise as AdaptiveCruise\n",
    );
    dir.write("topology/system.rsdl", &text);
    let (client, server) = start(uri_of(dir.path()));
    let edit = rename_at(
        &client,
        10,
        contracts.clone(),
        find_pos(SERVICE_NAMES, "AdaptiveCruise", 0),
        "Cruising",
    );
    let edits = edits_for(&edit, &system);
    let expected = [
        range_of(&text, "AdaptiveCruise", 0),
        range_of(&text, "AdaptiveCruise", 3),
    ];
    assert_eq!(
        edits.len(),
        expected.len(),
        "only the import path and qualified doc link: {edits:?}"
    );
    for range in expected {
        assert!(
            edits
                .iter()
                .any(|edit| edit.range == range && edit.new_text == "Cruising")
        );
    }
    let declaration_edits = edits_for(&edit, &contracts);
    assert_eq!(declaration_edits.len(), 2);
    for occurrence in [0, 1] {
        let range = range_of(SERVICE_NAMES, "AdaptiveCruise", occurrence);
        assert!(
            declaration_edits
                .iter()
                .any(|edit| edit.range == range && edit.new_text == "Cruising"),
            "{range:?}: {declaration_edits:?}"
        );
    }
    shut_down(&client, 11);
    server.join().unwrap().unwrap();
}

#[test]
fn service_imports_support_hover_definition_and_references_in_both_profiles() {
    let dir = TempDir::new("service-import-navigation");
    let (contracts, system) = write_service_workspace(&dir);
    let extra_text = "package veh.adas\nimport veh.adas.AdaptiveCruise as Imported\n";
    let extra = uri_of(&dir.write("adas/import.ridl", extra_text));
    let (client, server) = start(uri_of(dir.path()));
    let expected = range_of(SERVICE_NAMES, "AdaptiveCruise", 0);
    for (id, uri, text) in [(10, system, SERVICE_USES), (20, extra, extra_text)] {
        let cursor = pos_in(text, "import veh.adas.AdaptiveCruise", 0, 18);
        let hover = hover_at(&client, id, uri.clone(), cursor).expect("service import hover");
        let lt::HoverContents::Markup(markup) = hover.contents else {
            panic!("markdown hover")
        };
        assert!(
            markup
                .value
                .contains("service veh.adas.AdaptiveCruise : CruiseControl"),
            "{}",
            markup.value
        );
        let location = scalar_location(definition_at(&client, id + 1, uri.clone(), cursor));
        assert_eq!(location.uri, contracts);
        assert_eq!(location.range, expected);
        let references = references_at(&client, id + 2, uri.clone(), cursor, true).unwrap();
        assert!(
            references
                .iter()
                .any(|r| r.uri == uri && r.range == range_of(text, "AdaptiveCruise", 0)),
            "{references:?}"
        );
    }
    shut_down(&client, 30);
    server.join().unwrap().unwrap();
}

#[test]
fn service_member_link_references_use_only_the_service_segment() {
    let dir = TempDir::new("service-member-references");
    let (contracts, _) = write_service_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));
    let declaration = references_at(
        &client,
        10,
        contracts.clone(),
        find_pos(SERVICE_NAMES, "AdaptiveCruise", 0),
        true,
    )
    .unwrap();
    let references = references_at(
        &client,
        11,
        contracts.clone(),
        pos_in(SERVICE_NAMES, "[AdaptiveCruise.level]", 0, 2),
        true,
    );
    assert_eq!(references, Some(declaration));
    assert_eq!(
        references_at(
            &client,
            12,
            contracts,
            pos_in(SERVICE_NAMES, "[AdaptiveCruise.level]", 0, 17),
            true
        ),
        None
    );
    shut_down(&client, 13);
    server.join().unwrap().unwrap();
}

#[test]
fn service_see_completion_offers_declarations_and_members() {
    let dir = TempDir::new("service-see-completion");
    let (contracts, _) = write_service_workspace(&dir);
    let (client, server) = start(uri_of(dir.path()));
    for (id, prefix, expected) in [
        (10, "@see ", "Inline"),
        (11, "@see Inline.", "level"),
        (12, "@see AdaptiveCruise.", "level"),
    ] {
        let text = format!("{SERVICE_NAMES}\n/// {prefix}\ntype Extra: integer\n");
        did_open(&client, &contracts, &text);
        let items = complete_at(&client, id, contracts.clone(), pos_after(&text, prefix, 0));
        assert!(labels(&items).contains(&expected), "{items:?}");
    }
    shut_down(&client, 13);
    server.join().unwrap().unwrap();
}

fn start_release(root: lt::Uri, version: &str) -> (Connection, ServerThread) {
    let (server_side, client) = Connection::memory();
    let version = version.to_string();
    let server =
        std::thread::spawn(move || ridl_lsp::server::run_with_version(server_side, Some(&version)));
    initialize(&client, Some(root));
    (client, server)
}

fn release_open(client: &Connection, uri: &lt::Uri, text: &str) {
    notify::<lt::notification::DidOpenTextDocument>(
        client,
        lt::DidOpenTextDocumentParams {
            text_document: lt::TextDocumentItem {
                uri: uri.clone(),
                language_id: "toml".into(),
                version: 1,
                text: text.into(),
            },
        },
    );
}

fn release_change(client: &Connection, uri: &lt::Uri, text: &str) {
    notify::<lt::notification::DidChangeTextDocument>(
        client,
        lt::DidChangeTextDocumentParams {
            text_document: lt::VersionedTextDocumentIdentifier {
                uri: uri.clone(),
                version: 2,
            },
            content_changes: vec![lt::TextDocumentContentChangeEvent {
                range: None,
                range_length: None,
                text: text.into(),
            }],
        },
    );
}

/// A request barrier collects every preceding publication without waiting for
/// a notification that an unimplemented handler might never send.
fn release_publications(client: &Connection) -> Vec<lt::PublishDiagnosticsParams> {
    client.sender.send(Request::new(900.into(), "textDocument/codeAction".into(), serde_json::json!({
        "textDocument": {"uri": "file:///release-barrier"}, "range": range((0,0),(0,0)), "context": {"diagnostics": []}
    })).into()).unwrap();
    let mut publications = Vec::new();
    loop {
        match recv(client) {
            Message::Response(_) => return publications,
            Message::Notification(n) if n.method == "textDocument/publishDiagnostics" => {
                publications.push(serde_json::from_value(n.params).unwrap());
            }
            Message::Notification(n) => {
                assert_ne!(
                    n.method, "window/showMessage",
                    "unexpected window/showMessage: {}",
                    n.params
                );
            }
            _ => {}
        }
    }
}

fn release_manifest(pin: &str) -> String {
    format!("[package]\nname = \"demo\"\nversion = \"1.0.0\"\nridl-version = \"{pin}\"\n")
}

#[test]
fn release_refusal_is_published_on_manifest_value() {
    let dir = TempDir::new("release-value");
    let text = release_manifest("0.24.0");
    let manifest = uri_of(&dir.write("ridl.toml", &text));
    dir.write("lib.typl", BROKEN);
    let (client, server) = start_release(uri_of(dir.path()), "editor-v0.23.2");
    let publications = release_publications(&client);
    let published = publications
        .iter()
        .find(|p| p.uri == manifest)
        .expect("manifest diagnostic");
    assert_eq!(codes(&published.diagnostics), ["MANI-026"]);
    let span = ridl_lsp::convert::line_index(&text).text_range(published.diagnostics[0].range);
    assert_eq!(
        &text[usize::from(span.start())..usize::from(span.end())],
        "\"0.24.0\""
    );
    assert!(
        published.diagnostics[0]
            .message
            .contains("running release is 0.23.2")
    );
    assert_eq!(publications.len(), 1);
    shut_down(&client, 901);
    server.join().unwrap().unwrap();
}

fn release_raw(client: &Connection, method: &str, params: serde_json::Value) -> serde_json::Value {
    client
        .sender
        .send(Request::new(902.into(), method.into(), params).into())
        .unwrap();
    next_response(client)
        .response_result
        .expect("request succeeds")
}

#[test]
fn release_refusal_replaces_analysis_and_recovers_from_manifest_buffer() {
    let dir = TempDir::new("release-buffer");
    let disk = release_manifest("0.23.0");
    let manifest = uri_of(&dir.write("ridl.toml", &disk));
    let source = uri_of(&dir.write("lib.typl", "package demo\ntype Disk: integer\n"));
    let outside = TempDir::new("release-outside");
    let overlay = uri_of(&outside.path().join("lib.typl"));
    let (client, server) = start_release(uri_of(dir.path()), "0.23.2");
    release_open(&client, &source, "package demo\ntype Buffer: integer\n");
    release_open(&client, &overlay, BROKEN);
    assert!(hover_at(&client, 10, source.clone(), pos(1, 6)).is_some());
    release_open(&client, &manifest, &disk);
    release_change(&client, &manifest, &release_manifest("0.24.0"));
    let publications = release_publications(&client);
    assert!(
        publications
            .iter()
            .any(|p| p.uri == source && p.diagnostics.is_empty())
    );
    assert!(
        publications
            .iter()
            .any(|p| p.uri == overlay && p.diagnostics.is_empty())
    );
    assert_eq!(
        codes(
            &publications
                .iter()
                .rev()
                .find(|p| p.uri == manifest)
                .unwrap()
                .diagnostics
        ),
        ["MANI-026"]
    );
    assert!(hover_at(&client, 11, source.clone(), pos(1, 6)).is_none());
    let fresh = uri_of(&dir.path().join("fresh.typl"));
    release_open(&client, &fresh, BROKEN);
    release_change(&client, &source, "package demo\ntype Recovered: integer\n");
    for uri in [&source, &overlay, &fresh] {
        let position = serde_json::json!({"textDocument": {"uri": uri}, "position": pos(1,6)});
        for method in [
            "textDocument/hover",
            "textDocument/definition",
            "textDocument/prepareRename",
        ] {
            assert!(
                release_raw(&client, method, position.clone()).is_null(),
                "{method}"
            );
        }
        for (method, params) in [
            ("textDocument/completion", position.clone()),
            (
                "textDocument/references",
                serde_json::json!({"textDocument":{"uri":uri},"position":pos(1,6),"context":{"includeDeclaration":true}}),
            ),
            (
                "textDocument/documentSymbol",
                serde_json::json!({"textDocument":{"uri":uri}}),
            ),
            ("workspace/symbol", serde_json::json!({"query":""})),
            (
                "textDocument/inlayHint",
                serde_json::json!({"textDocument":{"uri":uri},"range":range((0,0),(3,0))}),
            ),
            (
                "textDocument/formatting",
                serde_json::json!({"textDocument":{"uri":uri},"options":{"tabSize":4,"insertSpaces":true}}),
            ),
            (
                "textDocument/rename",
                serde_json::json!({"textDocument":{"uri":uri},"position":pos(1,6),"newName":"Other"}),
            ),
        ] {
            let value = release_raw(&client, method, params);
            assert!(
                value.is_null() || value.as_array().is_some_and(Vec::is_empty),
                "{method}: {value}"
            );
        }
        assert!(code_actions_at(&client, 20, uri, range((0, 0), (5, 0))).is_empty());
    }
    release_change(&client, &manifest, &disk);
    let publications = release_publications(&client);
    assert!(
        publications
            .iter()
            .any(|p| p.uri == manifest && p.diagnostics.is_empty())
    );
    let hover = hover_at(&client, 30, source.clone(), pos(1, 6)).expect("recovered buffer hover");
    assert!(format!("{hover:?}").contains("Recovered"));
    assert!(hover_at(&client, 31, fresh, pos(1, 6)).is_some());
    assert_eq!(
        std::fs::read_to_string(dir.path().join("ridl.toml")).unwrap(),
        disk
    );
    notify::<lt::notification::DidCloseTextDocument>(
        &client,
        lt::DidCloseTextDocumentParams {
            text_document: lt::TextDocumentIdentifier { uri: manifest },
        },
    );
    assert!(hover_at(&client, 32, source, pos(1, 6)).is_some());
    shut_down(&client, 903);
    server.join().unwrap().unwrap();
}

#[test]
fn release_refusal_does_not_publish_for_opened_or_changed_sources() {
    let dir = TempDir::new("release-source-publications");
    let manifest = uri_of(&dir.write("ridl.toml", &release_manifest("0.24.0")));
    let source = uri_of(&dir.path().join("unsaved.typl"));
    let (client, server) = start_release(uri_of(dir.path()), "0.23.2");
    release_publications(&client);

    did_open(&client, &source, BROKEN);
    let publications = release_publications(&client);
    assert!(
        publications.iter().all(|p| p.uri != source),
        "opening a source during refusal must not publish for it: {publications:?}"
    );
    assert!(hover_at(&client, 10, source.clone(), pos(1, 6)).is_none());

    let changed = BROKEN.replace("Speed", "Changed");
    release_change(&client, &source, &changed);
    let publications = release_publications(&client);
    assert!(
        publications.iter().all(|p| p.uri != source),
        "changing a source during refusal must not publish for it: {publications:?}"
    );
    assert!(hover_at(&client, 11, source.clone(), pos(1, 6)).is_none());

    // The same unsaved source must produce diagnostics after recovery; this
    // also checks that edits made during refusal are retained.
    release_open(&client, &manifest, &release_manifest("0.23.0"));
    let publications = release_publications(&client);
    assert!(
        publications
            .iter()
            .any(|p| p.uri == source && !p.diagnostics.is_empty()),
        "recovery analyzes the retained source: {publications:?}"
    );
    let hover = hover_at(&client, 12, source, pos(1, 6)).expect("recovered source hover");
    assert!(format!("{hover:?}").contains("Changed"));
    shut_down(&client, 903);
    server.join().unwrap().unwrap();
}

#[test]
fn root_manifest_disk_change_reloads_workspace() {
    let dir = TempDir::new("release-disk");
    let manifest_path = dir.write("ridl.toml", &release_manifest("0.23.0"));
    let manifest = uri_of(&manifest_path);
    let source = uri_of(&dir.write("lib.typl", "package demo\ntype Value: integer\n"));
    let (client, server) = start_release(uri_of(dir.path()), "v0.23.2");
    assert!(hover_at(&client, 10, source.clone(), pos(1, 6)).is_some());
    for (pin, kind, refused) in [
        ("0.24.0", lt::FileChangeType::CHANGED, true),
        ("0.23.0", lt::FileChangeType::CREATED, false),
    ] {
        std::fs::write(&manifest_path, release_manifest(pin)).unwrap();
        notify::<lt::notification::DidChangeWatchedFiles>(
            &client,
            lt::DidChangeWatchedFilesParams {
                changes: vec![lt::FileEvent {
                    uri: manifest.clone(),
                    typ: kind,
                }],
            },
        );
        let publications = release_publications(&client);
        assert!(
            publications.iter().any(|p| p.uri == manifest),
            "manifest reload publication"
        );
        let published = publications.iter().find(|p| p.uri == manifest).unwrap();
        assert_eq!(
            codes(&published.diagnostics),
            if refused { vec!["MANI-026"] } else { vec![] }
        );
        assert_eq!(
            hover_at(&client, 11, source.clone(), pos(1, 6)).is_none(),
            refused
        );
    }
    shut_down(&client, 903);
    server.join().unwrap().unwrap();
}

#[test]
fn pin_workspace_action_preserves_toml_and_is_idempotent() {
    for text in [
        "# keep\n[package] # header\nname = \"demo\"\nversion = \"1.0.0\"\n[imports]\n",
        "# keep\n[workspace] # header\nmembers = []\n[imports]\n",
        "workspace = { members = [] } # keep\n[imports]\n",
        "# keep\nworkspace.members = []\n[imports]\n",
        "# keep\r\n[workspace] # header\r\nmembers = []\r\n[imports]\r\n",
        "[workspace] # no final newline",
    ] {
        let dir = TempDir::new("pin-action");
        let manifest = uri_of(&dir.write("ridl.toml", text));
        let (client, server) = start_release(uri_of(dir.path()), "0.23.2");
        let actions = code_actions_at(&client, 10, &manifest, range((0, 0), (0, 0)));
        assert_eq!(actions.len(), 1, "{text}");
        let action = &actions[0];
        assert_eq!(action.title, "Pin this workspace to ridl 0.23.2");
        assert_eq!(action.kind, Some(lt::CodeActionKind::REFACTOR_REWRITE));
        let edit = single_edit(action, &manifest);
        assert_eq!(edit.range.start, edit.range.end);
        let offset = usize::from(ridl_lsp::convert::line_index(text).offset(edit.range.start));
        let mut after = text.to_string();
        after.insert_str(offset, &edit.new_text);
        let parsed: toml::Table = toml::from_str(&after).expect("the edit preserves valid TOML");
        let owner = parsed
            .get("workspace")
            .or_else(|| parsed.get("package"))
            .unwrap();
        assert_eq!(
            owner.get("ridl-version").and_then(toml::Value::as_str),
            Some("0.23.2")
        );
        let mut restored = after.clone();
        restored.replace_range(offset..offset + edit.new_text.len(), "");
        assert_eq!(restored, text, "all original bytes survive");
        assert!(edit.new_text.contains("ridl-version = \"0.23.2\""));
        if text.contains("\r\n") {
            assert!(!edit.new_text.replace("\r\n", "").contains('\n'));
        }
        release_open(&client, &manifest, &after);
        assert!(code_actions_at(&client, 11, &manifest, range((0, 0), (0, 0))).is_empty());
        shut_down(&client, 903);
        server.join().unwrap().unwrap();
    }
}

fn assert_no_pin_action(text: &str, version: &str) {
    let dir = TempDir::new("pin-no-action");
    let manifest = uri_of(&dir.write("ridl.toml", text));
    let (client, server) = start_release(uri_of(dir.path()), version);
    assert!(code_actions_at(&client, 10, &manifest, range((0, 0), (0, 0))).is_empty());
    shut_down(&client, 903);
    server.join().unwrap().unwrap();
}

#[test]
fn pin_workspace_action_rejects_existing_invalid_pin() {
    assert_no_pin_action("[workspace]\nmembers = []\nridl-version = 42\n", "0.23.2");
}

#[test]
fn pin_workspace_action_rejects_invalid_toml() {
    assert_no_pin_action("[workspace]\nmembers = [\n", "0.23.2");
}

#[test]
fn pin_workspace_action_rejects_ambiguous_modes() {
    assert_no_pin_action(
        "[workspace]\nmembers = []\n[package]\nname = \"demo\"\n",
        "0.23.2",
    );
}

#[test]
fn pin_workspace_action_rejects_release_below_floor() {
    assert_no_pin_action("[workspace]\nmembers = []\n", "0.22.0");
}

#[test]
fn pin_workspace_action_rejects_member_manifest() {
    let dir = TempDir::new("pin-member");
    write_workspace(&dir);
    let (client, server) = start_release(uri_of(dir.path()), "0.23.2");
    assert!(
        code_actions_at(
            &client,
            10,
            &uri_of(&dir.path().join("app/ridl.toml")),
            range((0, 0), (0, 0))
        )
        .is_empty()
    );
    shut_down(&client, 903);
    server.join().unwrap().unwrap();
}

#[test]
fn release_unparsable_display_version_uses_running_release() {
    let dir = TempDir::new("release-fallback");
    let running = ridlc::running_release();
    let pin = format!("{}.0.0", running.major + 1);
    let manifest = uri_of(&dir.write("ridl.toml", &release_manifest(&pin)));
    let (client, server) = start_release(uri_of(dir.path()), "editor-v0.23.2-test");
    let publications = release_publications(&client);
    let diagnostic = &publications
        .iter()
        .find(|p| p.uri == manifest)
        .unwrap()
        .diagnostics[0];
    assert_eq!(codes(std::slice::from_ref(diagnostic)), ["MANI-026"]);
    assert!(
        diagnostic
            .message
            .contains(&format!("running release is {running}"))
    );
    shut_down(&client, 903);
    server.join().unwrap().unwrap();
}

#[test]
fn root_manifest_disk_event_uses_open_buffer() {
    let dir = TempDir::new("release-disk-buffer");
    let disk = release_manifest("0.23.0");
    let manifest_path = dir.write("ridl.toml", &disk);
    let manifest = uri_of(&manifest_path);
    let (client, server) = start_release(uri_of(dir.path()), "0.23.2");
    release_open(&client, &manifest, &release_manifest("0.24.0"));
    release_publications(&client);
    std::fs::write(&manifest_path, &disk).unwrap();
    notify::<lt::notification::DidChangeWatchedFiles>(
        &client,
        lt::DidChangeWatchedFilesParams {
            changes: vec![lt::FileEvent {
                uri: manifest.clone(),
                typ: lt::FileChangeType::CHANGED,
            }],
        },
    );
    let publications = release_publications(&client);
    assert_eq!(
        codes(
            &publications
                .iter()
                .find(|p| p.uri == manifest)
                .unwrap()
                .diagnostics
        ),
        ["MANI-026"]
    );
    notify::<lt::notification::DidCloseTextDocument>(
        &client,
        lt::DidCloseTextDocumentParams {
            text_document: lt::TextDocumentIdentifier {
                uri: manifest.clone(),
            },
        },
    );
    let publications = release_publications(&client);
    assert!(
        publications
            .iter()
            .any(|p| p.uri == manifest && p.diagnostics.is_empty())
    );
    shut_down(&client, 903);
    server.join().unwrap().unwrap();
}

#[test]
#[cfg(unix)]
fn root_manifest_inspection_error_is_reported() {
    let dir = TempDir::new("release-manifest-inspection-error");
    let text = release_manifest("0.23.0");
    let manifest_path = dir.write("ridl.toml", &text);
    let manifest = uri_of(&manifest_path);
    let source = uri_of(&dir.write("lib.typl", "package demo\ntype Value: integer\n"));
    let (client, server) = start_release(uri_of(dir.path()), "0.23.2");
    release_open(&client, &manifest, &text);
    release_publications(&client);
    assert!(hover_at(&client, 10, source.clone(), pos(1, 6)).is_some());

    std::fs::remove_file(&manifest_path).unwrap();
    std::os::unix::fs::symlink("ridl.toml", &manifest_path).unwrap();
    let error = std::fs::metadata(&manifest_path).expect_err("the manifest symlink loops");
    notify::<lt::notification::DidChangeWatchedFiles>(
        &client,
        lt::DidChangeWatchedFilesParams {
            changes: vec![lt::FileEvent {
                uri: manifest.clone(),
                typ: lt::FileChangeType::CHANGED,
            }],
        },
    );
    let shown = show_messages_before_answer(&client, 11);
    assert_eq!(
        shown.len(),
        1,
        "manifest inspection errors must be shown: {shown:?}"
    );
    assert_eq!(shown[0].typ, lt::MessageType::ERROR);
    assert!(shown[0].message.contains("could not reload"), "{shown:?}");
    assert!(
        shown[0].message.contains(manifest_path.to_str().unwrap()),
        "{shown:?}"
    );
    assert!(shown[0].message.contains(&error.to_string()), "{shown:?}");

    release_change(&client, &manifest, &text);
    assert!(show_messages_before_answer(&client, 12).is_empty());
    std::fs::remove_file(&manifest_path).unwrap();
    std::fs::write(&manifest_path, &text).unwrap();
    release_change(&client, &manifest, &text);
    release_publications(&client);
    assert!(hover_at(&client, 13, source, pos(1, 6)).is_some());
    shut_down(&client, 903);
    server.join().unwrap().unwrap();
}

#[test]
fn root_manifest_deletion_clears_analysis() {
    let dir = TempDir::new("release-delete");
    let manifest = dir.write("ridl.toml", &release_manifest("0.23.0"));
    let source = uri_of(&dir.write("lib.typl", "package demo\ntype Value: integer\n"));
    let (client, server) = start_release(uri_of(dir.path()), "0.23.2");
    assert!(hover_at(&client, 10, source.clone(), pos(1, 6)).is_some());
    std::fs::remove_file(&manifest).unwrap();
    notify::<lt::notification::DidChangeWatchedFiles>(
        &client,
        lt::DidChangeWatchedFilesParams {
            changes: vec![lt::FileEvent {
                uri: uri_of(&manifest),
                typ: lt::FileChangeType::DELETED,
            }],
        },
    );
    assert!(hover_at(&client, 11, source, pos(1, 6)).is_none());
    shut_down(&client, 903);
    server.join().unwrap().unwrap();
}

#[test]
fn pin_workspace_action_respects_requested_kind() {
    let dir = TempDir::new("pin-kind");
    let manifest = uri_of(&dir.write("ridl.toml", "[workspace]\nmembers = []\n"));
    let (server_side, client) = Connection::memory();
    let server =
        std::thread::spawn(move || ridl_lsp::server::run_with_version(server_side, Some("0.23.2")));
    let caps = initialize(&client, Some(uri_of(dir.path())));
    let Some(lt::CodeActionProviderCapability::Options(options)) = caps.code_action_provider else {
        panic!("action kinds advertised");
    };
    assert!(
        options
            .code_action_kinds
            .unwrap()
            .contains(&lt::CodeActionKind::REFACTOR_REWRITE)
    );
    for (kind, count) in [
        ("quickfix", 0),
        ("source", 0),
        ("refactor", 1),
        ("refactor.rewrite", 1),
    ] {
        let result = release_raw(
            &client,
            "textDocument/codeAction",
            serde_json::json!({"textDocument":{"uri":manifest},"range":range((0,0),(0,0)),"context":{"diagnostics":[],"only":[kind]}}),
        );
        assert_eq!(result.as_array().unwrap().len(), count, "{kind}");
    }
    shut_down(&client, 903);
    server.join().unwrap().unwrap();
}

#[test]
fn pin_workspace_action_ignores_header_text_inside_string() {
    let dir = TempDir::new("pin-string-header");
    let text = "note = '''\n[workspace]\n'''\n[workspace] # real header\nmembers = []\n";
    let manifest = uri_of(&dir.write("ridl.toml", text));
    let (client, server) = start_release(uri_of(dir.path()), "0.23.2");
    let actions = code_actions_at(&client, 10, &manifest, range((0, 0), (0, 0)));
    assert_eq!(actions.len(), 1);
    let edit = single_edit(&actions[0], &manifest);
    assert_eq!(
        edit.range.start,
        pos(4, 0),
        "insert after the actual table header"
    );
    shut_down(&client, 903);
    server.join().unwrap().unwrap();
}

#[test]
fn root_manifest_deletion_ignores_buffer_until_watched_create() {
    let dir = TempDir::new("release-delete-buffer");
    let corrected = release_manifest("0.23.0");
    let manifest_path = dir.write("ridl.toml", &corrected);
    let manifest = uri_of(&manifest_path);
    let source_text = "package demo\ntype Value: integer\n";
    let source = uri_of(&dir.write("lib.typl", source_text));
    let (client, server) = start_release(uri_of(dir.path()), "0.23.2");
    release_open(&client, &source, source_text);
    assert!(hover_at(&client, 10, source.clone(), pos(1, 6)).is_some());
    release_open(&client, &manifest, &release_manifest("0.24.0"));
    release_publications(&client);
    std::fs::remove_file(&manifest_path).unwrap();
    notify::<lt::notification::DidChangeWatchedFiles>(
        &client,
        lt::DidChangeWatchedFilesParams {
            changes: vec![lt::FileEvent {
                uri: manifest.clone(),
                typ: lt::FileChangeType::DELETED,
            }],
        },
    );
    // Collect both events before asserting so the regression also checks the
    // reload error raised when a deleted manifest's buffer becomes compatible.
    release_change(&client, &manifest, &corrected);
    let publications = release_publications(&client);
    assert!(
        publications
            .iter()
            .any(|p| p.uri == manifest && p.diagnostics.is_empty()),
        "deletion clears the manifest refusal: {publications:?}"
    );
    assert!(publications.iter().all(|p| p.diagnostics.is_empty()));
    assert!(hover_at(&client, 11, source.clone(), pos(1, 6)).is_none());

    std::fs::write(&manifest_path, &corrected).unwrap();
    notify::<lt::notification::DidChangeWatchedFiles>(
        &client,
        lt::DidChangeWatchedFilesParams {
            changes: vec![lt::FileEvent {
                uri: manifest,
                typ: lt::FileChangeType::CREATED,
            }],
        },
    );
    release_publications(&client);
    assert!(hover_at(&client, 12, source, pos(1, 6)).is_some());
    shut_down(&client, 903);
    server.join().unwrap().unwrap();
}

#[test]
fn member_manifest_events_do_not_reload_the_workspace() {
    let dir = TempDir::new("member-manifest-events");
    dir.write("ridl.toml", "[workspace]\nmembers = [\"p\"]\n");
    std::fs::create_dir(dir.path().join("p")).unwrap();
    let text = "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n";
    let member = uri_of(&dir.write("p/ridl.toml", text));
    let source = uri_of(&dir.write("p/lib.typl", "package demo\ntype Value: integer\n"));
    let (client, server) = start_release(uri_of(dir.path()), "0.23.2");
    release_publications(&client);
    // If member events trigger a reload, this disk change becomes visible.
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"p\"]\nridl-version = \"0.24.0\"\n",
    );
    release_open(&client, &member, text);
    release_change(&client, &member, text);
    notify::<lt::notification::DidCloseTextDocument>(
        &client,
        lt::DidCloseTextDocumentParams {
            text_document: lt::TextDocumentIdentifier {
                uri: member.clone(),
            },
        },
    );
    notify::<lt::notification::DidChangeWatchedFiles>(
        &client,
        lt::DidChangeWatchedFilesParams {
            changes: vec![lt::FileEvent {
                uri: member,
                typ: lt::FileChangeType::CHANGED,
            }],
        },
    );
    let publications = release_publications(&client);
    assert!(
        !publications
            .iter()
            .any(|p| codes(&p.diagnostics).contains(&"MANI-026")),
        "{publications:?}"
    );
    assert!(
        hover_at(&client, 910, source, pos(1, 6)).is_some(),
        "member events retain workspace analysis"
    );
    shut_down(&client, 911);
    server.join().unwrap().unwrap();
}

/// A single-member workspace whose `Screen` nests `Widget` by name and by
/// count (ADR-0037). Returns the URI of the source file.
const NESTED_SOURCE: &str = "package veh.ui\n\
\n\
/// A widget that a screen holds.\n\
interface Widget {\n\
\x20 signal level : integer [0..100] @10ms\n\
}\n\
\n\
interface Screen {\n\
\x20 slot0 : Widget\n\
\x20 slots : [Widget; 3]\n\
}\n";

fn write_nested_workspace(dir: &TempDir) -> lt::Uri {
    dir.write(
        "ridl.toml",
        "[package]\nname = \"veh.ui\"\nversion = \"1.0.0\"\n",
    );
    uri_of(&dir.write("ui.ridl", NESTED_SOURCE))
}

/// Hover on the interface a nested member names shows that interface, in the
/// named and in the indexed form.
#[test]
fn hover_on_a_nested_member_target_shows_the_interface() {
    let dir = TempDir::new("ridl-hover-nested");
    let ui = write_nested_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    for (needle, occurrence) in [("slot0 : Widget", 0), ("[Widget; 3]", 0)] {
        let start = find_pos(NESTED_SOURCE, needle, occurrence);
        let offset = needle.find("Widget").expect("the target is in the needle") as u32 + 2;
        let value = hover_markdown(
            &client,
            10,
            ui.clone(),
            pos(start.line, start.character + offset),
        );
        assert!(value.contains("veh.ui.Widget"), "{needle}: {value}");
        assert!(
            value.contains("A widget that a screen holds"),
            "{needle}: the interface's doc: {value}"
        );
    }

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

/// Hover on a nested member's name shows the member with its target, and the
/// count of the indexed form in its source spelling.
#[test]
fn hover_on_a_nested_member_shows_its_target_and_count() {
    let dir = TempDir::new("ridl-hover-nested-member");
    let ui = write_nested_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let value = hover_markdown(&client, 10, ui.clone(), find_pos(NESTED_SOURCE, "slots", 0));
    assert!(
        value.contains("nested Screen.slots : [Widget; 3]"),
        "the member, its target and its count: {value}"
    );
    let value = hover_markdown(&client, 11, ui, find_pos(NESTED_SOURCE, "slot0", 0));
    assert!(
        value.contains("nested Screen.slot0 : Widget\n"),
        "the named form has no count: {value}"
    );

    shut_down(&client, 12);
    server.join().expect("thread joins").expect("clean exit");
}

/// Goto-definition on the interface a nested member names jumps to its
/// declaration.
#[test]
fn goto_definition_on_a_nested_member_target() {
    let dir = TempDir::new("ridl-goto-nested");
    let ui = write_nested_workspace(&dir);
    let root = uri_of(dir.path());
    let (client, server) = start(root);

    let name = find_pos(NESTED_SOURCE, "interface Widget", 0);
    let name_start = name.character + "interface ".len() as u32;
    for needle in ["slot0 : Widget", "[Widget; 3]"] {
        let start = find_pos(NESTED_SOURCE, needle, 0);
        let offset = needle.find("Widget").expect("the target is in the needle") as u32 + 2;
        let response = definition_at(
            &client,
            10,
            ui.clone(),
            pos(start.line, start.character + offset),
        )
        .unwrap_or_else(|| panic!("{needle}: the target resolves"));
        let location = match response {
            lt::GotoDefinitionResponse::Scalar(location) => location,
            other => panic!("expected a single location, got {other:?}"),
        };
        assert_eq!(location.uri.as_str(), ui.as_str());
        assert_eq!(
            location.range,
            range((name.line, name_start), (name.line, name_start + 6)),
            "{needle}: the `Widget` name span",
        );
    }

    shut_down(&client, 11);
    server.join().expect("thread joins").expect("clean exit");
}

#[test]
fn contract_package_names_support_navigation_and_rename() {
    let dir = TempDir::new("contract-names");
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"vocab\", \"app\", \"alias\"]\n[lints]\nmissing-docs = \"allow\"\nunneeded-import-alias = \"allow\"\n",
    );
    for member in ["vocab", "app", "alias"] {
        std::fs::create_dir(dir.path().join(member)).unwrap();
        dir.write(
            &format!("{member}/ridl.toml"),
            &format!("[package]\nname = \"demo.{member}\"\nversion = \"1.0.0\"\n"),
        );
    }
    let vocab = "package demo.vocab
type Lvl : integer [0..10]
const TOP : Lvl = 9
enum Mode { OFF = 0 ON = 1 }
interface Local {
  query read(lvl: Lvl, mode: Mode): Lvl [
    require lvl <= TOP && mode == Mode.ON
    ensure result <= TOP && mode == Mode.ON
  ] @[..1s]
}
";
    let app = "package demo.app
import demo.vocab.Lvl
import demo.vocab.TOP
import demo.vocab.Mode
interface Ctl {
  signal level : Lvl @[1s..2s]
  query read(lvl: Lvl, mode: Mode): Lvl [
    require level <= TOP && mode == Mode.ON
    ensure result <= TOP && mode == Mode.ON
  ] @[..1s]
}
service Inline {
  signal level : Lvl @[1s..2s]
  query read(lvl: Lvl, mode: Mode): Lvl [
    require lvl <= TOP && level <= TOP && mode == Mode.ON
    ensure result <= TOP && mode == Mode.ON
  ] @[..1s]
}
";
    let alias = "package demo.alias
import demo.vocab.Lvl
import demo.vocab.TOP as LIMIT
import demo.vocab.Mode as State
interface Aliased {
  query read(lvl: Lvl, mode: State): Lvl [
    require lvl <= LIMIT && mode == State.ON
    ensure result <= LIMIT && mode == State.ON
  ] @[..1s]
}
";
    let files = [
        (uri_of(&dir.write("vocab/lib.ridl", vocab)), vocab),
        (uri_of(&dir.write("app/lib.ridl", app)), app),
        (uri_of(&dir.write("alias/lib.ridl", alias)), alias),
    ];
    let (client, server) = start(uri_of(dir.path()));
    let mut all_edits: [Vec<lt::TextEdit>; 3] = Default::default();
    let mut id = 10;
    for (name, alias_name, new_name, offsets) in [
        ("TOP", "LIMIT", "MAXIMUM", [1..3, 1..6, 1..3]),
        ("Mode", "State", "Setting", [1..4, 1..7, 1..4]),
    ] {
        let declaration = find_pos(vocab, name, 0);
        let references = references_at(&client, id, files[0].0.clone(), declaration, false)
            .expect("declaration references");
        id += 1;
        let mut expected = Vec::new();
        for (index, ((uri, text), occurrences)) in files.iter().zip(offsets).enumerate() {
            let spelling = if index == 2 { alias_name } else { name };
            // The alias occurs first in the import, as does each unaliased
            // name in the importing package.
            for occurrence in occurrences {
                expected.push(lt::Location {
                    uri: uri.clone(),
                    range: range_of(text, spelling, occurrence),
                });
            }
        }
        assert_eq!(references.len(), expected.len(), "{name}: {references:?}");
        for location in &expected {
            assert!(references.contains(location), "{name}: {location:?}");
        }
        let edit = rename_at(&client, id, files[0].0.clone(), declaration, new_name);
        id += 1;
        for (index, (uri, text)) in files.iter().enumerate() {
            let spelling = if index == 2 { alias_name } else { name };
            let cursor = find_pos(text, spelling, if name == "Mode" { 2 } else { 1 });
            assert_eq!(
                references_at(&client, id, uri.clone(), cursor, false),
                Some(references.clone())
            );
            id += 1;
            assert_eq!(rename_at(&client, id, uri.clone(), cursor, new_name), edit);
            id += 1;
            let location = scalar_location(definition_at(&client, id, uri.clone(), cursor));
            assert_eq!(location.uri, files[0].0);
            assert_eq!(location.range, range_of(vocab, name, 0));
            id += 1;
            assert_eq!(
                hover_markdown(&client, id, uri.clone(), cursor),
                hover_markdown(&client, id + 1, files[0].0.clone(), declaration)
            );
            id += 2;
            let edits = edits_for(&edit, uri);
            assert_eq!(
                edits.len(),
                if index == 2 {
                    1
                } else {
                    expected.iter().filter(|loc| loc.uri == *uri).count() + 1
                }
            );
            for change in &edits {
                assert_eq!(
                    change.range,
                    range(
                        (change.range.start.line, change.range.start.character),
                        (
                            change.range.start.line,
                            change.range.start.character + name.len() as u32
                        )
                    )
                );
                assert_eq!(change.new_text, new_name);
            }
            all_edits[index].extend(edits);
        }
    }
    for (index, head) in [(0, "Mode.ON"), (1, "Mode.ON"), (2, "State.ON")] {
        let (uri, text) = &files[index];
        let cursor = pos_in(text, head, 0, 6);
        let location = scalar_location(definition_at(&client, id, uri.clone(), cursor));
        assert_eq!(location.uri, files[0].0);
        assert_eq!(location.range, range_of(vocab, "ON", 0));
        assert!(references_at(&client, id + 1, uri.clone(), cursor, false).is_none());
        assert!(prepare_rename_at(&client, id + 2, uri.clone(), cursor).is_none());
        id += 3;
    }
    for (((_, text), mut edits), member) in
        files.iter().zip(all_edits).zip(["vocab", "app", "alias"])
    {
        edits.sort_by_key(|edit| (edit.range.start.line, edit.range.start.character));
        let mut updated = text.to_string();
        for edit in edits.iter().rev() {
            let start = edit.range.start;
            let end = edit.range.end;
            let line_start: usize = text
                .split_inclusive('\n')
                .take(start.line as usize)
                .map(str::len)
                .sum();
            assert_eq!(start.line, end.line);
            let span = line_start + start.character as usize..line_start + end.character as usize;
            assert!(matches!(&text[span.clone()], "TOP" | "Mode"));
            updated.replace_range(span, &edit.new_text);
        }
        dir.write(&format!("{member}/lib.ridl"), &updated);
    }
    let mut output =
        ridlc::compile_workspace(&mut ridl_core::RidlDatabase::default(), dir.path()).unwrap();
    ridl_core::lint::apply_lint_levels(&mut output.diagnostics, &output.sources, &output.lints);
    assert!(output.diagnostics.is_empty(), "{:?}", output.diagnostics);
    shut_down(&client, id + 1);
    server.join().unwrap().unwrap();
}

#[test]
fn contract_local_names_shadow_package_names() {
    let dir = TempDir::new("contract-shadowing");
    // Uppercase local names and a lowercase constant exercise recovery from
    // case-convention diagnostics without changing the checker's scope order.
    let text = "package demo
type Lvl : integer [0..10]
const TOP : Lvl = 9
const result : Lvl = 9
enum Mode { TOP = 0 ON = 1 }
interface Ctl {
  signal TOP : Lvl @[1s..2s]
  query read(TOP: Lvl): Lvl [ require TOP > 0 ensure result <= TOP ] @[..1s]
  query sample(): Lvl [ require TOP > 0 ensure result <= TOP ] @[..1s]
  command choose(mode: Mode) [ require mode == Mode.TOP ] @[..1s]
}
service Inline {
  signal TOP : Lvl @[1s..2s]
  query sample(): Lvl [ require TOP > 0 ensure result <= TOP ] @[..1s]
}
";
    let uri = write_demo_file(&dir, "demo.ridl", text);
    let (client, server) = start(uri_of(dir.path()));
    let refs = references_at(&client, 10, uri.clone(), find_pos(text, "TOP", 0), false).unwrap();
    // The first ensure reads the parameter, the next two read the constant.
    assert_eq!(refs.len(), 2, "{refs:?}");
    for occurrence in 1..=2 {
        let cursor = pos_in(text, "ensure result <= TOP", occurrence, 17);
        assert!(refs.iter().any(|loc| loc.range.start == cursor));
    }
    let edit = rename_at(
        &client,
        17,
        uri.clone(),
        find_pos(text, "TOP", 0),
        "MAXIMUM",
    );
    let edits = edits_for(&edit, &uri);
    assert_eq!(edits.len(), 3);
    assert_eq!(edits[0].range, range_of(text, "TOP", 0));
    for reference in refs {
        assert!(edits.iter().any(|edit| edit.range == reference.range));
    }
    for (cursor, definition) in [
        (pos_in(text, "require TOP", 0, 8), range_of(text, "TOP", 3)),
        (pos_in(text, "require TOP", 1, 8), range_of(text, "TOP", 2)),
        (pos_in(text, "require TOP", 2, 8), range_of(text, "TOP", 9)),
        (pos_in(text, "Mode.TOP", 0, 5), range_of(text, "TOP", 1)),
    ] {
        assert!(prepare_rename_at(&client, 11, uri.clone(), cursor).is_none());
        assert!(
            rename_raw(&client, 18, uri.clone(), cursor, "MAXIMUM")
                .response_result
                .is_err()
        );
        assert!(references_at(&client, 12, uri.clone(), cursor, false).is_none());
        assert_eq!(
            scalar_location(definition_at(&client, 13, uri.clone(), cursor)).range,
            definition
        );
    }
    assert_eq!(
        references_at(&client, 19, uri.clone(), find_pos(text, "result", 0), false),
        Some(Vec::new())
    );
    let result = pos_in(text, "ensure result", 0, 8);
    assert!(prepare_rename_at(&client, 14, uri.clone(), result).is_none());
    assert!(references_at(&client, 15, uri.clone(), result, false).is_none());
    shut_down(&client, 16);
    server.join().unwrap().unwrap();
}

#[test]
fn contract_rename_rejects_local_capture() {
    let dir = TempDir::new("contract-capture");
    let text = "package demo
type Lvl : integer [0..10]
const TOP : Lvl = 9
enum Mode { ON = 1 }
interface Ctl {
  signal SIGNAL : Lvl @[1s..2s]
  command c(PARAM: Lvl, Setting: Mode) [ require PARAM <= TOP && Setting == Mode.ON ] @[..1s]
  command s() [ require SIGNAL <= TOP ] @[..1s]
  command unrelated(UNRELATED: Lvl) [ require UNRELATED > 0 ] @[..1s]
  query e(POST: Lvl): Lvl [ ensure result <= TOP && POST > 0 ] @[..1s]
}
service Inline {
  signal INLINE : Lvl @[1s..2s]
  command s() [ require INLINE <= TOP ] @[..1s]
}
interface Other {
  signal SAFE : Lvl @[1s..2s]
  query q(): Lvl [ ensure result <= TOP ] @[..1s]
}
";
    let uri = write_demo_file(&dir, "demo.ridl", text);
    let (client, server) = start(uri_of(dir.path()));
    for (old, new) in [
        ("TOP", "PARAM"),
        ("TOP", "SIGNAL"),
        ("TOP", "POST"),
        ("TOP", "INLINE"),
        ("Mode", "Setting"),
    ] {
        let response = rename_raw(&client, 10, uri.clone(), find_pos(text, old, 0), new);
        assert!(
            response
                .response_result
                .as_ref()
                .is_err_and(|error| error.message.contains("already names")),
            "{old} -> {new}: {response:?}"
        );
    }
    for new in ["SAFE", "UNRELATED"] {
        let edit = rename_at(&client, 11, uri.clone(), find_pos(text, "TOP", 0), new);
        assert_eq!(edits_for(&edit, &uri).len(), 6);
    }
    shut_down(&client, 12);
    server.join().unwrap().unwrap();
}

#[test]
fn contract_rename_checks_capture_in_importing_packages() {
    let dir = TempDir::new("contract-capture-imports");
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"vocab\", \"app\", \"alias\"]\n",
    );
    for member in ["vocab", "app", "alias"] {
        std::fs::create_dir(dir.path().join(member)).unwrap();
        dir.write(
            &format!("{member}/ridl.toml"),
            &format!("[package]\nname = \"demo.{member}\"\nversion = \"1.0.0\"\n"),
        );
    }
    let vocab = "package demo.vocab
type Lvl : integer [0..10]
const TOP : Lvl = 9
";
    let app = "package demo.app
import demo.vocab.Lvl
import demo.vocab.TOP
interface Ctl {
  command c(OTHER: Lvl) [ require OTHER <= TOP ] @[..1s]
}
";
    // The clause spells the constant with the alias, so a parameter with the
    // new name does not capture it.
    let alias = "package demo.alias
import demo.vocab.Lvl
import demo.vocab.TOP as LIMIT
interface Aliased {
  command c(PARAM: Lvl) [ require PARAM <= LIMIT ] @[..1s]
}
";
    let vocab_uri = uri_of(&dir.write("vocab/lib.ridl", vocab));
    let app_uri = uri_of(&dir.write("app/lib.ridl", app));
    let alias_uri = uri_of(&dir.write("alias/lib.ridl", alias));
    let (client, server) = start(uri_of(dir.path()));
    let cursor = find_pos(vocab, "TOP", 0);
    let response = rename_raw(&client, 10, vocab_uri.clone(), cursor, "OTHER");
    assert!(
        response
            .response_result
            .as_ref()
            .is_err_and(|error| error.message.contains("already names")),
        "{response:?}"
    );
    let edit = rename_at(&client, 11, vocab_uri, cursor, "PARAM");
    assert_eq!(edits_for(&edit, &app_uri).len(), 2);
    let edits = edits_for(&edit, &alias_uri);
    assert_eq!(edits.len(), 1, "{edits:?}");
    assert_eq!(edits[0].range, range_of(alias, "TOP", 0));
    shut_down(&client, 12);
    server.join().unwrap().unwrap();
}

#[test]
fn contract_shadowed_enum_head() {
    let dir = TempDir::new("contract-shadowed-enum");
    let text = "package demo
type Lvl : integer [0..10]
enum Mode { ON = 1 }
interface Ctl {
  signal Mode : Lvl @[1s..2s]
  command s() [ require Mode.ON > 0 ] @[..1s]
}
interface Other {
  command c(Mode: Lvl) [ require Mode.ON > 0 ] @[..1s]
  command d(mode: Mode) [ require mode == Mode.ON ] @[..1s]
}
";
    let uri = write_demo_file(&dir, "demo.ridl", text);
    let (client, server) = start(uri_of(dir.path()));
    let refs = references_at(&client, 10, uri.clone(), find_pos(text, "Mode", 0), false).unwrap();
    // Only `d` names the enum: its parameter type and its clause head.
    let ranges: Vec<_> = refs.iter().map(|loc| loc.range).collect();
    assert_eq!(ranges.len(), 2, "{ranges:?}");
    for occurrence in [5, 6] {
        assert!(ranges.contains(&range_of(text, "Mode", occurrence)));
    }
    shut_down(&client, 11);
    server.join().unwrap().unwrap();
}

#[test]
fn contract_result_enum_head() {
    let dir = TempDir::new("contract-result-enum");
    let text = "package demo
enum result { ON = 1 }
interface Ctl {
  command c(mode: result) [ require mode == result.ON ] @[..1s]
  query q(): integer [ ensure result.ON == result.ON ] @[..1s]
}
";
    let uri = write_demo_file(&dir, "demo.ridl", text);
    let (client, server) = start(uri_of(dir.path()));
    let cursor = pos_in(text, "result.ON", 0, 1);
    assert_eq!(
        definition_at(&client, 10, uri.clone(), cursor),
        Some(lt::GotoDefinitionResponse::Scalar(lt::Location {
            uri: uri.clone(),
            range: range_of(text, "result", 0),
        }))
    );
    let refs = references_at(&client, 11, uri.clone(), find_pos(text, "result", 0), false).unwrap();
    assert!(
        refs.iter()
            .any(|loc| loc.range == range_of(text, "result", 2))
    );
    // In the `ensure`, `result` is the return value and not the enum.
    let in_ensure = pos_in(text, "ensure result", 0, 8);
    assert_eq!(definition_at(&client, 12, uri.clone(), in_ensure), None);
    let edit = rename_at(&client, 13, uri.clone(), cursor, "Mode");
    assert_eq!(edits_for(&edit, &uri).len(), 3);
    shut_down(&client, 14);
    server.join().unwrap().unwrap();
}

const SECOND_LOCAL_CONTRACT: &str = "package demo
type Lvl : integer [0..10]
const TOP : Lvl = 9
interface Ctl {
  signal first : Lvl @[1s..2s]
  signal TOP : Lvl @[1s..2s]
  command c(first: Lvl, TOP: Lvl) [ require TOP > 0 ] @[..1s]
  command s() [ require TOP > 0 ] @[..1s]
}
";

#[test]
fn contract_second_local_definitions() {
    let dir = TempDir::new("contract-second-local");
    let text = SECOND_LOCAL_CONTRACT;
    let uri = write_demo_file(&dir, "demo.ridl", text);
    let (client, server) = start(uri_of(dir.path()));
    for (use_index, decl_index) in [(0, 2), (1, 1)] {
        let cursor = pos_in(text, "require TOP", use_index, 9);
        assert_eq!(
            scalar_location(definition_at(&client, 10, uri.clone(), cursor)).range,
            range_of(text, "TOP", decl_index)
        );
        assert!(references_at(&client, 11, uri.clone(), cursor, false).is_none());
    }
    shut_down(&client, 13);
    server.join().unwrap().unwrap();
}

#[test]
fn contract_shadowed_hover() {
    let dir = TempDir::new("contract-shadowed-hover");
    let text = SECOND_LOCAL_CONTRACT;
    let uri = write_demo_file(&dir, "demo.ridl", text);
    let (client, server) = start(uri_of(dir.path()));
    for (use_index, expected) in [(0, "param Ctl.c.TOP"), (1, "signal Ctl.TOP")] {
        let value = hover_markdown(
            &client,
            12,
            uri.clone(),
            pos_in(text, "require TOP", use_index, 9),
        );
        assert!(value.contains(expected), "{value}");
    }
    shut_down(&client, 13);
    server.join().unwrap().unwrap();
}

#[test]
fn contract_result_value_definition() {
    let dir = TempDir::new("contract-result-value");
    let text = "package demo
type Lvl : integer [0..10]
const result : Lvl = 9
interface Ctl {
  signal result : Lvl @[1s..2s]
  query q(): Lvl [ ensure result > 0 ] @[..1s]
  command c(result: Lvl) [ require result > 0 ] @[..1s]
  command s() [ require result > 0 ] @[..1s]
}
";
    let uri = write_demo_file(&dir, "demo.ridl", text);
    let (client, server) = start(uri_of(dir.path()));
    assert!(
        definition_at(
            &client,
            10,
            uri.clone(),
            pos_in(text, "ensure result", 0, 8)
        )
        .is_none()
    );
    assert_eq!(
        scalar_location(definition_at(
            &client,
            11,
            uri.clone(),
            pos_in(text, "require result", 0, 9)
        ))
        .range,
        range_of(text, "result", 3)
    );
    // In a `require`, the reserved name takes precedence over the signal.
    assert!(
        definition_at(
            &client,
            13,
            uri.clone(),
            pos_in(text, "require result", 1, 9)
        )
        .is_none()
    );
    shut_down(&client, 12);
    server.join().unwrap().unwrap();
}

#[test]
fn contract_non_value_names_are_not_references() {
    let dir = TempDir::new("contract-non-values");
    let text = "package demo
type Lvl : integer [0..10]
struct Data { value : Lvl }
enum Mode { ON = 1 }
interface Ctl {
  command c() [ require Mode == Mode.member && Lvl == Data ] @[..1s]
  command d() [ require Mode.On > 0 ] @[..1s]
}
";
    let uri = write_demo_file(&dir, "demo.ridl", text);
    let (client, server) = start(uri_of(dir.path()));
    for (pattern, offset) in [
        ("Mode == ", 1),
        ("Mode.member", 1),
        ("Mode.On", 1),
        ("Lvl == ", 1),
        ("== Data", 4),
    ] {
        let cursor = pos_in(text, pattern, 0, offset);
        assert!(
            references_at(&client, 10, uri.clone(), cursor, false).is_none(),
            "{pattern}"
        );
        assert!(
            definition_at(&client, 11, uri.clone(), cursor).is_none(),
            "{pattern}"
        );
    }
    shut_down(&client, 12);
    server.join().unwrap().unwrap();
}
