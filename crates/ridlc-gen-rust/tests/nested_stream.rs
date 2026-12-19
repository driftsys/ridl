//! The plugin answers a nested member whose interface has a stream member or
//! an upload with one error diagnostic and no file. The refusal is the Rust
//! backend's own: `ridl build` refuses the same member with RIDL-168 only for
//! `--emit rust` and `--emit typescript`, so a plugin reaches the backend's
//! refusal.

use std::path::Path;
use std::time::Duration;

use ridl_core::RidlDatabase;
use ridl_ir::codegen::{self, v1};
use ridlc::plugin::{Plugin, run};

/// The `nested-face` request of one package, with the `flatbuffers` encoding
/// so that the backend emits the face, and with the last member of the target
/// of one nested slot marked as streamed. `pick` chooses the slot from the
/// pairs of interface index and slot index of every nested slot, in model
/// order, and `mark` chooses the target member to mark from the members of
/// that target. The result holds the name of the chosen nested member.
fn request_with_a_streamed_target(
    pick: impl Fn(&[(usize, usize)]) -> (usize, usize),
    mark: impl Fn(&[v1::NestedTargetMember]) -> usize,
) -> (v1::CodegenRequest, String) {
    let entry = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("ridlc")
        .join("tests")
        .join("corpus")
        .join("nested-face");
    let mut db = RidlDatabase::default();
    let output = ridlc::compile_workspace(&mut db, &entry).expect("the corpus entry loads");
    let package = &output.checked[0].ir;
    let others = [package, &output.std_ir];
    let options = vec![v1::BackendOption {
        key: "encodings".to_string(),
        value: "flatbuffers".to_string(),
    }];
    let mut request =
        ridlc::codegen_request(&package.name, package, &others, &[], options, None, None);
    let v1::Model { interfaces, .. } = request.model.as_mut().expect("a model");
    let mut nested: Vec<(usize, usize)> = Vec::new();
    for (i, interface) in interfaces.iter().enumerate() {
        for (s, slot) in interface.slots.iter().enumerate() {
            if matches!(
                slot.occupant,
                Some(v1::interaction_slot::Occupant::Nested(_))
            ) {
                nested.push((i, s));
            }
        }
    }
    let (i, s) = pick(&nested);
    let Some(v1::interaction_slot::Occupant::Nested(slot)) =
        interfaces[i].slots[s].occupant.as_mut()
    else {
        unreachable!("the pair names a nested slot");
    };
    let member = slot.name.as_ref().expect("a name").declared.clone();
    let members = &mut slot.target.as_mut().expect("a target").members;
    let at = mark(members);
    members[at].streamed = true;
    (request, member)
}

/// The index of the last target member, a query in the corpus.
fn last(members: &[v1::NestedTargetMember]) -> usize {
    members.len() - 1
}

fn answer(request: &v1::CodegenRequest) -> v1::CodegenResponse {
    let plugin = Plugin {
        language: "rust".to_string(),
        executable: env!("CARGO_BIN_EXE_ridlc-gen-rust").into(),
    };
    run(&plugin, request, Duration::from_secs(120)).expect("a response")
}

fn assert_refused_at(response: &v1::CodegenResponse, member: &str) {
    assert!(response.files.is_empty(), "{response:?}");
    assert_eq!(response.diagnostics.len(), 1, "{response:?}");
    assert!(codegen::has_error(response));
    let message = &response.diagnostics[0].message;
    assert!(message.contains("driftsys/ridl#1516"), "{message}");
    assert!(message.contains(&format!(".{member}`")), "{message}");
}

#[test]
fn a_nested_target_with_a_streamed_member_is_refused() {
    let (request, member) = request_with_a_streamed_target(|nested| nested[0], last);
    assert_refused_at(&answer(&request), &member);
}

#[test]
fn a_streamed_target_of_a_later_slot_of_an_interface_is_refused() {
    let (request, member) = request_with_a_streamed_target(
        |nested| {
            let first = nested[0].0;
            *nested
                .iter()
                .rfind(|(interface, _)| *interface == first)
                .expect("a slot")
        },
        last,
    );
    assert_refused_at(&answer(&request), &member);
}

#[test]
fn a_streamed_target_of_a_later_interface_is_refused() {
    let (request, member) =
        request_with_a_streamed_target(|nested| *nested.last().expect("a nested slot"), last);
    assert_refused_at(&answer(&request), &member);
}

/// The corpus declares a command without a stream parameter before the last
/// member of the target, and the test marks it as streamed in the request, as
/// an upload is. A refusal restricted to the last member or to a query does not
/// refuse it.
#[test]
fn a_streamed_command_that_is_not_the_last_member_is_refused() {
    let (request, member) = request_with_a_streamed_target(
        |nested| nested[0],
        |members| {
            let at = members
                .iter()
                .position(|member| member.kind == v1::Kind::Command as i32)
                .expect("a command member");
            assert!(at + 1 < members.len(), "the command is not the last member");
            at
        },
    );
    assert_refused_at(&answer(&request), &member);
}
