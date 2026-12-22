//! The plugin generates a nested member whose interface has a stream member or
//! an upload. The backend writes the outer face with the `Streams` of each
//! instance, so the plugin answers with its files and no diagnostic. The
//! request is built from a checked source, so its model marks the members that
//! carry a stream.

use std::time::Duration;

use ridl_ir::codegen::{self, v1};
use ridlc::plugin::{Plugin, run};

/// The request of one package, with the `flatbuffers` encoding so that the
/// backend emits the face.
fn request_of(source: &str) -> v1::CodegenRequest {
    let output = ridlc::compile("nested_stream.ridl", source);
    let options = vec![v1::BackendOption {
        key: "encodings".to_string(),
        value: "flatbuffers".to_string(),
    }];
    ridlc::codegen_request(
        &output.package.name,
        &output.package,
        &[&output.package],
        &[],
        options,
        None,
        None,
    )
}

fn answer(request: &v1::CodegenRequest) -> v1::CodegenResponse {
    let plugin = Plugin {
        language: "rust".to_string(),
        executable: env!("CARGO_BIN_EXE_ridlc-gen-rust").into(),
    };
    run(&plugin, request, Duration::from_secs(120)).expect("a response")
}

/// The text of the one file the plugin wrote.
fn generated(response: &v1::CodegenResponse) -> &str {
    assert!(!codegen::has_error(response), "{response:?}");
    assert!(response.diagnostics.is_empty(), "{response:?}");
    let [file] = response.files.as_slice() else {
        panic!("one file expected: {response:?}");
    };
    let Some(v1::generated_file::Content::Text(text)) = &file.content else {
        panic!("a text file expected: {file:?}");
    };
    text
}

/// A nested interface with a stream of named elements, a byte stream, and an
/// upload, under an indexed and a named member.
#[test]
fn a_nested_target_with_a_stream_member_and_an_upload_is_generated() {
    let request = request_of(
        r#"
package nested.stream

type Level : integer [0..100]

interface Widget {
  query feed(n: Level): <Level> @[..1s]
  query raw(n: Level): <bytes> @[..1s]
  command put(data: <bytes>) @[..1s]
}

interface Screen {
  slots : [Widget; 2]
  other : Widget
}
"#,
    );
    let response = answer(&request);
    let text = generated(&response);
    assert!(text.contains(">>::streams_claim::<"), "{text}");
    assert!(text.contains(">>::streams_drive::<"), "{text}");
}

/// The first interface that nests the streaming one has no stream member of
/// its own, and a later one has calls and nests it too.
#[test]
fn a_later_interface_that_nests_a_streaming_interface_is_generated() {
    let request = request_of(
        r#"
package nested.later

type Level : integer [0..100]

interface Widget {
  query feed(n: Level): <Level> @[..1s]
}

interface Plain {
  command setLevel(level: Level) @[..50ms]
}

interface Screen {
  command dim(level: Level) @[..50ms]
  widgets : [Widget; 3]
}

interface Panel {
  plain : Plain
  widget : Widget
}
"#,
    );
    let response = answer(&request);
    let text = generated(&response);
    assert!(text.contains(">>::streams_claim::<"), "{text}");
}
