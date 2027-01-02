//! The `ridl diff` IR-snapshot compare engine.
//!
//! The engine compares two resolved IR v2 snapshots and classifies every
//! difference as a [`Change`] with a [`Category`] and a [`Verdict`]. It reads
//! only the IR — never source — so the comparison is honest against exactly
//! what a backend sees (ADR-0008 decision 14, concept note §9.1). Placement is
//! deliberate: this crate is an engine surfaced by the `ridl` facade, never by
//! `ridlc`, so the compiler stays a pure source→IR function (the ISO 26262
//! tool-qualification boundary, ADR-0008 decision 9).
//!
//! Per-side context entry points also attribute to surviving old consumer uses
//! the breaking changes of remote declarations, remote layout growth, integer
//! width changes and scalar constraint changes (ADR-0031 decision 13; ADR-0008
//! decision 14 for scalar constraints).
//!
//! The comparison has two halves. The walk ([`walk`]) says *what* structurally
//! differs, emitting one [`Change`] per difference with a [`Category`]; the
//! classifier ([`classify`]) says which *direction* that difference moved
//! in and settles its [`Verdict`]. Splitting them is what lets a single
//! structural category — an appended interaction, a changed timing — carry
//! opposite verdicts depending on the direction, without the walk needing both
//! snapshots at every emission site.
//!
//! This module owns the vocabulary ([`Verdict`], [`Category`], [`Change`],
//! [`DiffReport`]), the set-level comparison ([`diff_sets`], and
//! [`diff_workspaces`] with the system headings of [`system`]), and rendering
//! ([`render_text`], [`render_json`]). It re-exports the snapshot loader
//! [`load_ir_json`] from `ridl-ir`, which owns it. The
//! classification table itself is documented per category by [`explain`], which
//! `ridl diff --explain` prints.

use ridl_ir::v2::{Package, System};

mod classify;
mod direction;
pub mod interface_verdict;
mod remote_inline;
pub mod system;
pub mod unit_verdict;
mod walk;

pub use classify::{absence_refused, category_from_word, classify, explain, is_above_high_water};
pub use interface_verdict::{ComparedInterface, compare_interfaces};
// Re-exported under its earlier path (ADR-0008 decision 9).
pub use ridl_ir::v2::{LoadError, load_ir_json};
pub use system::{SystemChange, SystemHeading, diff_systems};
pub use unit_verdict::{UnitVerdicts, unit_verdict};

#[cfg(test)]
mod tests;

/// The compatibility verdict of a change or of a whole report — ordered so
/// `Breaking > Compatible > Identical` and a report's verdict is the maximum
/// over its changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Verdict {
    /// No differences at all.
    Identical,
    /// A consumer built against the old snapshot still works.
    Compatible,
    /// A consumer built against the old snapshot may break.
    Breaking,
}

/// Declares the [`Category`] vocabulary once (ADR-0008 decision 21).
///
/// One list of variants expands to both the enum and the [`CATEGORIES`] array
/// that `ridl diff --explain` iterates, so a variant that never reaches
/// `CATEGORIES` cannot be written: there is no second list to forget. This
/// replaces the guard PR #163 shipped, which expanded one list into an
/// exhaustive `match` and an array *inside the test* — that narrowed the gap but
/// left `CATEGORIES` shadowed rather than produced, and an assertion comparing
/// two lists can be defeated by editing what feeds it.
///
/// A new variant therefore stops four functions compiling — [`classify`],
/// [`explain`], [`category_word`], and [`Category::compatible_changes_compose`]
/// — and reaches `CATEGORIES` with no second edit. Each of the four functions
/// denies
/// `clippy::wildcard_enum_match_arm` and
/// `clippy::match_wildcard_for_single_variants` to enforce exhaustive matches. The
/// second lint is the load-bearing one: the first does not fire when the
/// wildcard covers a single variant, which is precisely the added-variant case,
/// so denying it alone leaves clippy green.
///
/// How far the wildcard gets before clippy stops it depends on what its body
/// says. `_ => todo!()` panics the `--explain` coverage test, and a bare
/// `_ => "unknown"` fails it — the row names no verdict. A wildcard whose text
/// happens to contain "compatible" passes all 115 tests. So the escape is real
/// but narrow, and `cargo test` alone catches the two careless spellings of it.
/// `just build` runs clippy so that the third is caught too.
///
/// What this does **not** close: rustc forces *an* arm, not the right one. A
/// new variant given an explicit arm that classifies compatible, or whose rule
/// row describes the wrong rule, still compiles and still passes. The [`explain`]
/// coverage test checks that each row names a verdict and that its word
/// round-trips; neither is proof that the row is correct.
macro_rules! declare_categories {
    (
        $(#[$enum_meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident,
            )+
        }
    ) => {
        $(#[$enum_meta])*
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                $variant,
            )+
        }

        /// Every category, in the order `--explain` lists them when asked for an
        /// unknown one.
        ///
        /// Generated from the [`Category`] declaration by
        /// [`declare_categories!`], not maintained beside it.
        //
        // The length counts the variants rather than being written down:
        // `${count(...)}` is still unstable (rust-lang/rust#83527), so the
        // count comes from the same repetition that fills the array.
        pub const CATEGORIES: [$name; [$(stringify!($variant)),+].len()] =
            [$($name::$variant),+];
    };
}

declare_categories! {
    /// The kind of a single difference. The walk emits the structural categories;
    /// the classifier maps them to directional verdicts.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Category {
        /// A package-level declaration, interface, or service present only in the
        /// new snapshot.
        ///
        /// Also a member added to a used remote declaration, where that is
        /// breaking, at the consumer path (ADR-0031 decision 13).
        DeclAdded,
        /// A package-level declaration, interface, or service present only in the
        /// old snapshot. An interface is matched by its `interfaces.lock`
        /// number (lock design §7), so an interface here is one whose number
        /// is gone from the new snapshot and not retired there.
        ///
        /// Also a member removed from a used remote declaration, at the
        /// consumer path (ADR-0031 decision 13).
        DeclRemoved,
        /// An interface whose `interfaces.lock` number is the same on both
        /// sides and whose name changed (lock design §7). The number is the
        /// interface's identity and its routing key, so nothing moves on the
        /// wire; a rename is visible in source — it changes the generated
        /// identity-table names in both wire backends — so the text report
        /// lists it under the heading ([`heading`]). The path carries the new
        /// name; the detail carries the old and the new name.
        InterfaceRenamed,
        /// An interface whose number the old snapshot held and the new
        /// snapshot's retired entries list (lock design §7): the sanctioned
        /// removal of an interface, recorded by `ridl lock --retire`.
        InterfaceRetired,
        /// An interface matched by name across a provisional old side whose
        /// number is the same on both sides and whose provisional flag went
        /// from true to false: the number `ridl lock` froze in place. Nothing
        /// moves on the wire, but the catalog hash covers the number and the
        /// flag, so the hash changes and the text report lists it under the
        /// heading "compatible on the wire, may change the catalog hash"
        /// ([`heading`]). A number 0 on
        /// either side, from a snapshot written before the lock existed, is
        /// not compared. The path carries the name; the detail carries the
        /// old and the new number, each marked when it is provisional.
        InterfaceFrozen,
        /// A matched interface whose number differs between the two sides,
        /// whatever the two flags: a provisional number moved by a sibling
        /// added before it, or frozen as another number. The number is the
        /// routing key, so the change is breaking. A number 0 on either side,
        /// from a snapshot written before the lock existed, is not compared. The
        /// detail carries the old and the new number, each marked when it is
        /// provisional.
        InterfaceNumberChanged,
        /// A surviving composite member whose slot in the body changed — a
        /// struct field, enum value, enum-set bit or union arm — reported only
        /// when both bodies hold the same member names. For a struct field or
        /// union arm the slot is the ordinal, which is wire identity (typl
        /// §7.4), and the detail carries the old and new ordinal. An enum value
        /// or enum-set bit takes its identity from the explicit number it
        /// declares instead (typl §8, §9), so its slot is that number: the
        /// category reports a member whose number changed, with the old and
        /// new value or bit in the detail. When every difference between the
        /// two bodies is a changed number, the container's
        /// [`Category::ConstraintChanged`] is not reported beside it. A body
        /// of an enum or an enum set that differs only in order is
        /// [`Category::EnumReordered`] instead.
        ///
        /// Also a moved member of a used remote declaration, at the consumer
        /// path (ADR-0031 decision 13).
        MemberReordered,
        /// An enum or enum-set body whose difference is only order: its live
        /// values or bits reordered with no number changed, the enum's
        /// `reserved` list reordered with no entry added, removed or changed,
        /// or both. A value or bit takes its identity from the explicit number
        /// it declares (typl §8, §9), so nothing moves on the wire. The catalog
        /// hash covers only the declarations an interface reaches; when an
        /// interface reaches the enum or enum set, the order of its values or
        /// bits, and of an enum's reserved list, is part of the hash, so the
        /// hash changes then. The text report lists it under the heading that
        /// [`Category::InterfaceFrozen`] shares ([`heading`]). The path is the
        /// container's; there is no detail.
        EnumReordered,
        /// A new interaction added at the end of an interface (no earlier
        /// interaction shifted).
        InteractionAppended,
        /// A new interaction added before the end — an earlier interaction now
        /// sits after it (ridl §11: insert shifts ordinals, a wire break).
        InteractionInserted,
        /// A surviving interaction whose relative order within the interface
        /// changed (ridl §11: reorder shifts ordinals, a wire break).
        InteractionReordered,
        /// An interaction removed without leaving a `reserved` tombstone.
        InteractionRemoved,
        /// An interaction removed and replaced by a `reserved` tombstone in the
        /// same slot (ridl §11).
        InteractionRetired,
        /// A surviving interaction or declaration whose kind changed (signal to
        /// event, enum to scalar, etc.). Also a remote declaration reached by a
        /// surviving consumer use.
        KindChanged,
        /// The count of an indexed nested member (`[Widget; N]`) was raised.
        /// Each added index takes a fresh interface number (ADR-0037). The
        /// path is the member's; the detail is the old and the new count.
        NestedCountRaised,
        /// The count of an indexed nested member was lowered and the lock of
        /// the new side retires every removed index. A removed index the new
        /// lock does not retire is [`Category::DeclRemoved`], at the index's
        /// path. The path is the member's; the detail is the old and the new
        /// count.
        NestedCountLowered,
        /// A nested member renamed with `ridl lock --rename`: every instance
        /// keeps its interface number and the member keeps its ordinal. Listed
        /// under the heading "compatible on the wire, visible in source"
        /// ([`heading`]). The path is the new member's; the detail is the old
        /// and the new name.
        NestedMemberRenamed,
        /// A nested member that names another interface than before. The
        /// instances route to a different interface, so the change is
        /// breaking. The path is the member's; the detail is the old and the
        /// new interface.
        NestedTargetChanged,
        /// The first nested member of an interface that another interface
        /// nests: nesting is one level deep (RIDL-159), so the nesting
        /// interface no longer compiles. Compatible on the wire, listed under
        /// the heading "compatible on the wire, visible in source"
        /// ([`heading`]). The path is the new member's.
        NestedDepthIntroduced,
        /// A signal/event/fixed payload type changed.
        PayloadChanged,
        /// A query return type changed.
        ReturnChanged,
        /// A command/query parameter list changed.
        ParamsChanged,
        /// A signal/event resolved timing changed.
        TimingChanged,
        /// A command/query declared RPC bound changed (ADR-0015 decision 8).
        /// Separate from [`Category::TimingChanged`] because the direction of
        /// `min` inverts: on an RPC it constrains the caller, not the
        /// provider, so the signal/event rule must not be inherited silently.
        RpcBoundChanged,
        /// The payload limit declared for an interaction changed, was added or
        /// was removed (ADR-0030 decision 13). Any change is breaking: the
        /// limit is part of the catalog hash, so peers with different limits
        /// do not attach.
        LimitChanged,
        /// A command/query require/ensure clause set changed.
        ContractChanged,
        /// A name-paired interaction's family or operation shape changed
        /// (ADR-0012 decision 6).
        InteractionClassChanged,
        /// A derived wire width or scalar backing changed.
        ///
        /// Also a remote scalar that an interaction reaches, at the consumer
        /// path (ADR-0008 decision 14).
        WidthChanged,
        /// A scalar constraint (range, step, length, pattern) changed, or a
        /// composite member changed in place.
        ///
        /// Also a remote scalar that an interaction reaches, and a used remote
        /// composite changed in place, at the consumer path (ADR-0031
        /// decision 13).
        ConstraintChanged,
        /// A resolved or declared init value changed.
        ///
        /// Also a changed init of a used remote scalar type, or a changed value
        /// of a remote constant that a contract clause names, at the consumer
        /// path (ADR-0031 decision 13).
        InitChanged,
        /// A name that was a `reserved` tombstone is live again — an
        /// interaction inside an interface body.
        ReservedNameRedeclared,
        /// A service switched between the named list and an inline shape.
        /// Narrowed to the form switch by ADR-0015 decision 19: a changed
        /// list is read as a set by the two `ServiceInterface*` categories
        /// below.
        ServiceChanged,
        /// An interface in a service's set that the old snapshot's set did not
        /// hold (ADR-0015 decision 19 as amended on 2026-09-15: a service's
        /// list is a set of interface references).
        ServiceInterfaceAdded,
        /// An interface the old snapshot's set held that the new one does not.
        /// Compatible on the wire — the routing key does not contain the
        /// service — and visible in source, so the text report lists it under
        /// that heading ([`heading`]).
        ServiceInterfaceRemoved,
        /// Only doc comment, labels, or deprecation metadata changed.
        DocOnly,
        /// The visibility a declaration is published at changed. Separate from
        /// [`Category::DocOnly`] because `internal` removes the declaration from
        /// every out-of-package consumer (ADR-0002 §8), so the change has a
        /// direction.
        VisibilityChanged,
        /// A struct field appended, compatible under the generic rule, to a
        /// struct another head of the old side holds inline, when the field
        /// does not fit entirely inside the old head: the layout law places
        /// any of its bytes past the old head's size (ADR-0031 decision 10,
        /// the inline-append rule;
        /// `ridl diff --explain podbuf_inline_append` states it in full).
        /// Breaking when the comparison is judged for the `podbuf` encoding,
        /// compatible otherwise, listed under the heading "breaking under
        /// podbuf" ([`heading`]). The path is the appended field's; the
        /// detail names each inline use of the old side, a struct field as
        /// `<package>/<struct>/<field>` and an interaction's request, reply
        /// or fixed payload as `<package>/<interface>/<interaction>`.
        PodbufInlineAppend,
        /// A remote declaration held inline by an old consumer has a larger podbuf size.
        PodbufRemoteInlineGrowth,
        /// An enum value, an enum-set flag or a union arm appended, compatible
        /// under the generic rule, after which the podbuf integer of the enum
        /// or the enum set or the tag of the union is a different integer, by
        /// width or by signedness (ADR-0031 decision 10, the width rule;
        /// `ridl diff --explain podbuf_width_change` states it in full).
        /// Breaking when `podbuf` is among the encodings the comparison is
        /// judged for, compatible otherwise. Reported once per declaration,
        /// at `<package>/<decl>`, with the old and the new integer.
        PodbufWidthChange,
        /// Superseded by [`Category::StrictEnumAppend`], which is breaking for
        /// every encoding. The variant stays so that a report or a consumer
        /// that names the category still compiles; `ridl diff` no longer
        /// reports it.
        PodbufStrictEnumAppend,
        /// An enum value or an enum-set flag appended to an enum or an enum
        /// set, unless it is `open` on both sides; breaking for every encoding.
        /// ADR-0031 decision 12 states the rule and decision 13 the remote
        /// one; `ridl diff --explain strict_enum_append` states both in full.
        /// The path of a compared declaration is `<package>/<decl>`, with the
        /// appended names in the detail. A remote line is at the consumer
        /// path, with `<remote declaration>: <names>` values.
        StrictEnumAppend,
        /// An enum or an enum set that gained the `open` keyword: every
        /// reader of the old declaration already accepts the values it
        /// named, so the change is compatible. A value or flag appended in the
        /// same change is a [`Category::StrictEnumAppend`] beside this line.
        /// Reported at `<package>/<decl>`.
        EnumOpened,
        /// An enum or an enum set that lost the `open` keyword: a reader of
        /// the new declaration refuses a value that a producer of the old one
        /// may still send, so the change is breaking. The path of a compared
        /// declaration is `<package>/<decl>`. A remote line is at the consumer
        /// path, once per path and remote declaration, with
        /// `<remote declaration>: open` and `<remote declaration>: strict`
        /// values (ADR-0031 decision 13).
        EnumClosed,
        /// An enum-set flag appended, compatible under the generic rule, after
        /// which the FlatBuffers integer of the enum set is a different integer
        /// (ADR-0019 decision 10;
        /// `ridl diff --explain flatbuffers_width_change` states it in full).
        /// Breaking when `flatbuffers` is among the encodings the comparison
        /// is judged for, compatible otherwise. Reported once per declaration,
        /// at `<package>/<decl>`, with the old and the new integer.
        /// With per-side contexts, a remote declaration reached by a surviving
        /// old consumer use is reported once per consumer path and remote
        /// declaration, at the consumer path, with
        /// `<remote declaration>: <integer>` values. A side without remote
        /// context draws no remote width line; shared-context entry points
        /// do not report remote widths. A strict append draws no width line.
        FlatbuffersWidthChange,
        /// An enum-set flag appended, compatible under the generic rule,
        /// after which the proto3 scalar of the enum set is a different
        /// scalar (ADR-0017 decision 9;
        /// `ridl diff --explain proto3_width_change` states it in full).
        /// Breaking when `proto3` is among the encodings the comparison is
        /// judged for, compatible otherwise. Reported once per declaration,
        /// at `<package>/<decl>`, with the old and the new proto3 scalar.
        /// With per-side contexts, a remote declaration reached by a surviving
        /// old consumer use is reported once per consumer path and remote
        /// declaration, at the consumer path, with
        /// `<remote declaration>: <scalar>` values. A side without remote
        /// context draws no remote width line; shared-context entry points
        /// do not report remote widths. A strict append draws no width line.
        Proto3WidthChange,
    }
}

impl Category {
    /// Whether a compatible change of this category can compose with later
    /// compatible changes when carrying catalog history (ADR-0014 decision 15).
    #[deny(
        clippy::wildcard_enum_match_arm,
        clippy::match_wildcard_for_single_variants
    )]
    pub fn compatible_changes_compose(self) -> bool {
        match self {
            // Opening changes what a reader accepts. A subsequent append can
            // supply a value or bit that a reader built before opening refuses.
            Self::EnumOpened => false,

            // Lowering a count retires the numbers of the removed instances.
            // Raising it again gives the same instances new numbers, and a
            // consumer built before the lowering addresses the retired ones.
            Self::NestedCountLowered => false,

            // Additions preserve the identities of existing members. Struct
            // appends require legal absence, and enum appends require readers
            // that already accept unknown values or bits.
            Self::DeclAdded | Self::InteractionAppended | Self::NestedCountRaised => true,

            // Retirements reserve the old identities permanently; later
            // compatible additions cannot reuse them.
            Self::InterfaceRetired | Self::InteractionRetired => true,

            // Names, visibility, metadata, ordering by explicit enum values,
            // frozen flags, nesting depth and service membership leave the
            // existing wire identities and accepted values unchanged. When a
            // later member takes the old name of a renamed nested member, a
            // direct comparison matches the two by name and is breaking, but
            // the renamed instance keeps its number.
            Self::InterfaceRenamed
            | Self::InterfaceFrozen
            | Self::EnumReordered
            | Self::NestedMemberRenamed
            | Self::NestedDepthIntroduced
            | Self::ServiceInterfaceAdded
            | Self::ServiceInterfaceRemoved
            | Self::VisibilityChanged
            | Self::DocOnly => true,

            // A compatible scalar constraint change only widens sent values.
            // The provider accepts all previous requests; old consumers
            // receive no values of the widened type. A later interaction,
            // field or arm that sends the type to consumers makes the direct
            // comparison breaking, but a consumer built before the widening
            // does not read that interaction, field or arm.
            Self::ConstraintChanged => true,

            // Compatible timing and RPC-bound changes strengthen provider
            // guarantees or relax caller obligations. Compatible contract
            // changes remove requirements or add guarantees.
            Self::TimingChanged | Self::RpcBoundChanged | Self::ContractChanged => true,

            // These categories are always breaking, or breaking for their
            // respective encoding. History judges every encoding, so none
            // has a compatible history change to compose.
            Self::DeclRemoved
            | Self::InterfaceNumberChanged
            | Self::MemberReordered
            | Self::InteractionInserted
            | Self::InteractionReordered
            | Self::InteractionRemoved
            | Self::KindChanged
            | Self::NestedTargetChanged
            | Self::PayloadChanged
            | Self::ReturnChanged
            | Self::ParamsChanged
            | Self::LimitChanged
            | Self::InteractionClassChanged
            | Self::WidthChanged
            | Self::InitChanged
            | Self::ReservedNameRedeclared
            | Self::ServiceChanged
            | Self::PodbufInlineAppend
            | Self::PodbufRemoteInlineGrowth
            | Self::PodbufWidthChange
            | Self::PodbufStrictEnumAppend
            | Self::StrictEnumAppend
            | Self::EnumClosed
            | Self::FlatbuffersWidthChange
            | Self::Proto3WidthChange => true,
        }
    }
}

/// One difference between two snapshots, with an honest path into the IR and
/// the rendered before/after values where they apply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// A slash-separated path, e.g. `veh.cluster/VehicleStatus/doorOpened`.
    pub path: String,
    pub category: Category,
    pub verdict: Verdict,
    /// The rendered old value, absent when the change is an addition.
    pub before: Option<String>,
    /// The rendered new value, absent when the change is a removal.
    pub after: Option<String>,
    /// The ordinal the old side's interaction slot holds, for a change the
    /// interaction walk emits about a slot the old snapshot had: a removed,
    /// retired or redeclared interaction, or a dropped tombstone. `None` for
    /// every other change. It is the ordinal of the shape the walk matched, so
    /// a reader needs no second lookup of the old side by path.
    pub old_ordinal: Option<u32>,
    /// Whether the old side's slot was a `reserved` tombstone and not a live
    /// interaction. `false` when [`old_ordinal`](Change::old_ordinal) is `None`.
    pub old_was_tombstone: bool,
    /// Whether [`before`](Change::before) and [`after`](Change::after), in
    /// that order, are the pattern of a regex constant, which is source text.
    /// The text report shows such a side as it is, and writes a backslash of
    /// any other init or constant value as two. Not part of the JSON report.
    pub pattern_sides: (bool, bool),
}

impl Change {
    /// The dotted name of the package the change belongs to: the first
    /// segment of [`path`](Change::path). The walk builds the path as
    /// `<package>/<name>[/<member>...]`, and this accessor and
    /// [`declaration`](Change::declaration) are the one place that reads that
    /// layout back.
    pub fn package(&self) -> &str {
        self.path.split('/').next().unwrap_or_default()
    }

    /// The bare name of the package-level declaration, interface or service
    /// the change belongs to: the second segment of [`path`](Change::path), or
    /// `None` for a change to the package itself.
    pub fn declaration(&self) -> Option<&str> {
        self.path.split('/').nth(1)
    }
}

/// The result of a comparison: every change and the report-level verdict (the
/// maximum verdict over the changes; [`Verdict::Identical`] when there are
/// none).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffReport {
    pub changes: Vec<Change>,
    pub verdict: Verdict,
    /// The changes to the lowered system, each under its heading (rsdl
    /// reference §14). Only a change under
    /// [`SystemHeading::InstanceNumberChanged`] enters `verdict`, as breaking;
    /// the other headings carry no verdict. Empty unless
    /// both sides carry a system ([`diff_workspaces`]).
    pub system: Vec<SystemChange>,
}

/// Appends one change.
///
/// The verdict is stamped breaking here and settled by [`classify`] once the
/// walk of the containing package pair is complete — the classifier needs both
/// snapshots, which the walk does not carry down to every emission site.
/// Breaking is the safe placeholder: a change that somehow escaped
/// classification would gate rather than pass.
pub(crate) fn emit(
    changes: &mut Vec<Change>,
    path: String,
    category: Category,
    before: Option<String>,
    after: Option<String>,
) {
    changes.push(Change {
        path,
        category,
        verdict: Verdict::Breaking,
        before,
        after,
        old_ordinal: None,
        old_was_tombstone: false,
        pattern_sides: (false, false),
    });
}

/// Appends one change about an interaction slot the old snapshot had, and
/// records that slot's ordinal and whether it was a tombstone.
pub(crate) fn emit_old_slot(
    changes: &mut Vec<Change>,
    path: String,
    category: Category,
    before: Option<String>,
    after: Option<String>,
    old_ordinal: u32,
    old_was_tombstone: bool,
) {
    emit(changes, path, category, before, after);
    if let Some(change) = changes.last_mut() {
        change.old_ordinal = Some(old_ordinal);
        change.old_was_tombstone = old_was_tombstone;
    }
}

/// Whether an interface carries an identity: a frozen, non-zero number from
/// its unit's `interfaces.lock` (lock design §7). A provisional number is
/// no identity, and `number` 0 — never allocated — marks a snapshot published
/// before the lock existed. The walk matches by number only when both sides
/// have one, and the classifier re-finds the old side the same way.
pub(crate) fn frozen(interface: &ridl_ir::v2::Interface) -> bool {
    frozen_number(interface.number, interface.provisional)
}

/// [`frozen`] over a number and its provisional flag, which a nested
/// instance carries as an interface does.
pub(crate) fn frozen_number(number: u32, provisional: bool) -> bool {
    number != 0 && !provisional
}

/// Settles the verdict of every change the walk of one package pair produced.
/// `scope` is every package a reference to another package's declaration
/// resolves against ([`classify::classify_in`]); `encodings` is the list the
/// comparison is judged for ([`diff_refs_with`]).
///
/// A change's new side is in `new`, except for an interface whose number
/// moved to another package of the unit: the walk puts that package first in
/// the change's path, and the classifier reads the new side from it, so the
/// package is taken from `scope`, which holds every package of the new set.
fn classify_all(
    changes: &mut [Change],
    old: &Package,
    new: &Package,
    scope: &[&Package],
    encodings: &[&str],
    directions: &mut direction::DirectionCache,
) {
    for change in changes {
        let held_by = change.path.split('/').next().unwrap_or_default();
        let new = if held_by == new.name {
            new
        } else {
            scope
                .iter()
                .copied()
                .find(|package| package.name == held_by)
                .unwrap_or(new)
        };
        change.verdict = classify::classify_in(change, old, new, scope, encodings, directions);
    }
}

/// Assembles a [`DiffReport`], deriving the report verdict as the maximum over
/// its changes.
pub(crate) fn report(changes: Vec<Change>) -> DiffReport {
    let verdict = changes
        .iter()
        .map(|change| change.verdict)
        .max()
        .unwrap_or(Verdict::Identical);
    DiffReport {
        changes,
        verdict,
        system: Vec::new(),
    }
}

/// Compares two resolved packages. Matched packages share a name; the new
/// package's name is used as the path prefix.
///
/// Only the pair is in hand, so a type from another package does not resolve,
/// and a type the diff cannot resolve is reported as breaking: a struct field
/// appended with such a type classifies breaking (driftsys/ridl#598).
/// [`diff_sets_in`] resolves it.
pub fn diff_packages(old: &Package, new: &Package) -> DiffReport {
    let matching = walk::Matching::new(&[old], &[new]);
    let mut changes = Vec::new();
    walk::walk_packages(old, new, &matching, &mut changes);
    let mut changes = walk::fold_strict_enum_appends(changes, old, new);
    classify::drop_derived_layout_changes(
        &mut changes,
        (old, &[]),
        (new, &[]),
        |package| (package == old.name, package == new.name),
        false,
    );
    classify_all(&mut changes, old, new, &[], &[], &mut Default::default());
    report(changes)
}

/// Compares two sets of resolved packages, matching by package name, and
/// interface numbers within each unit ([`walk::Matching`]). A package present
/// only on the new side is a [`Category::DeclAdded`]; matched packages are
/// walked pairwise. A package present only on the old side is a
/// [`Category::DeclRemoved`] when its whole unit is gone from the new side,
/// and is walked declaration by declaration when the unit is still there, so
/// that an interface whose number moved to another package of the unit is
/// [`Category::InterfaceRenamed`] and one the unit retired is
/// [`Category::InterfaceRetired`].
///
/// [`diff_sets_in`] with no context: a type from a package outside `new`, such
/// as `ridl.std`, which no snapshot carries, does not resolve, and a type the
/// diff cannot resolve is reported as breaking.
pub fn diff_sets(old: &[Package], new: &[Package]) -> DiffReport {
    diff_sets_in(old, new, &[])
}

/// [`diff_sets`], with `context`: packages that a type reference resolves
/// against without being compared. This entry point shares one context.
/// `ridl diff` and the MCP server use per-side contexts through
/// [`diff_workspaces_with_contexts`]: the built-in `ridl.std` plus each side's
/// own remote packages, compiled from source or retained in a snapshot
/// directory, so historical layouts never borrow current remote definitions.
/// `ridl check`'s baseline desk check passes one shared context and judges no encoding.
pub fn diff_sets_in(old: &[Package], new: &[Package], context: &[Package]) -> DiffReport {
    let old: Vec<&Package> = old.iter().collect();
    let new: Vec<&Package> = new.iter().collect();
    let context: Vec<&Package> = context.iter().collect();
    diff_refs_in(&old, &new, &context)
}

/// [`diff_sets_in`] over borrowed packages, for a caller that holds the
/// packages by reference and would otherwise clone them. The comparison is
/// judged for no encoding: [`diff_refs_with`] with an empty list.
pub fn diff_refs_in(old: &[&Package], new: &[&Package], context: &[&Package]) -> DiffReport {
    diff_refs_with(old, new, context, &[])
}

/// [`diff_refs_in`], judged for `encodings`: the names a `[backend.<name>]
/// encodings` list writes (`flatbuffers`, `proto3`, `podbuf`). A snapshot
/// does not carry the encodings a workspace builds, so the caller names them.
///
/// Each of the three names has rules of its own: a struct field appended that
/// does not fit inside the old head of a struct another head of the old
/// side holds inline is [`Category::PodbufInlineAppend`], and an enum value,
/// an enum-set flag or a union arm appended that changes the integer of the
/// enum or the enum set or the union's tag is [`Category::PodbufWidthChange`];
/// each is
/// breaking when `podbuf` is in `encodings` and compatible otherwise. An enum
/// value or an enum-set flag appended to a declaration, unless it is `open` on
/// both sides, is
/// [`Category::StrictEnumAppend`], breaking under every list. An enum value or
/// an enum-set flag appended that changes the FlatBuffers integer is
/// [`Category::FlatbuffersWidthChange`], breaking when `flatbuffers` is in
/// `encodings` and compatible otherwise. An enum-set flag appended that
/// changes the proto3 scalar is [`Category::Proto3WidthChange`], breaking
/// when `proto3` is in `encodings` and compatible otherwise. Every other
/// category is judged the same under every list. The CLI and the MCP tool
/// refuse a name that is not one of the three before calling this; the engine
/// does not check it.
/// The podbuf rule lays the old side out over `old` and the context packages
/// `old` does not name, and the new side over `new` and `context`; a package
/// in both `new` and `context` is read at its first occurrence.
pub fn diff_refs_with(
    old: &[&Package],
    new: &[&Package],
    context: &[&Package],
    encodings: &[&str],
) -> DiffReport {
    diff_refs_scoped(old, new, context, context, encodings, false)
}

/// The side whose remote evidence cannot establish inline compatibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContextSide {
    Old,
    New,
}

impl std::fmt::Display for ContextSide {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Old => "old",
            Self::New => "new",
        })
    }
}

/// Why remote evidence cannot establish inline compatibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContextIssueReason {
    Missing,
    Unlayable,
    KindChanged,
}

/// Unusable evidence for a consumer-owned podbuf comparison.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContextIssue {
    pub path: String,
    pub declaration: String,
    pub side: ContextSide,
    pub reason: ContextIssueReason,
}

impl std::fmt::Display for ContextIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.reason {
            ContextIssueReason::Missing => write!(
                f,
                "{}: {} context is missing {}",
                self.path, self.side, self.declaration
            ),
            ContextIssueReason::Unlayable => write!(
                f,
                "{}: {} context cannot lay out {}",
                self.path, self.side, self.declaration
            ),
            ContextIssueReason::KindChanged => write!(
                f,
                "{}: {} context changes {} from a struct to another declaration kind",
                self.path, self.side, self.declaration
            ),
        }
    }
}

/// An explicit podbuf comparison cannot use its own side's remote evidence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextError {
    pub issues: Vec<ContextIssue>,
}

impl std::fmt::Display for ContextError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (index, issue) in self.issues.iter().enumerate() {
            if index != 0 {
                f.write_str("; ")?;
            }
            write!(f, "{issue}")?;
        }
        Ok(())
    }
}
impl std::error::Error for ContextError {}

/// Compares packages using independent source-side resolution scopes.
/// Missing remote evidence prevents only an explicit podbuf judgment.
/// Context packages resolve references without being compared themselves.
/// Local packages take precedence over context packages with the same name.
/// Growth is reported once per old consumer path and remote declaration;
/// issues are sorted by consumer path, declaration, then side.
pub fn diff_refs_with_contexts(
    old: &[&Package],
    new: &[&Package],
    old_context: &[&Package],
    new_context: &[&Package],
    encodings: &[&str],
) -> Result<DiffReport, ContextError> {
    let (result, issues) =
        diff_refs_with_contexts_partial(old, new, old_context, new_context, encodings);
    if encodings.contains(&"podbuf") && !issues.is_empty() {
        return Err(ContextError { issues });
    }
    Ok(result)
}

/// Compares complete scopes while retaining independent missing-evidence issues.
/// Each issue names its consumer path and the remote declaration; callers decide
/// what an issue means for the units that own or reach it (ADR-0031 decision 13).
/// Remote FlatBuffers and proto3 widths are reported once per consumer path
/// and remote declaration reached by a surviving old consumer use, at the
/// consumer path, with `<remote declaration>: <integer>` values under
/// FlatBuffers and `<remote declaration>: <scalar>` values under proto3. Only
/// the per-side context entry points report remote widths.
///
/// They also compare each remote declaration that a surviving old use reaches
/// by the rules of a local declaration, and report each breaking change at the
/// consumer path, once per path, remote declaration, member and category
/// (ADR-0031 decision 13). Compatible changes, documentation and visibility
/// draw no line. A side without remote context draws no remote line. This
/// comparison does not cover the verdicts that depend on `--encoding`
/// (ADR-0031 decision 13).
///
/// A remote scalar's constraint and width are the exception. A changed
/// constraint is reported at each surviving consumer interaction path, with the
/// direction rule of `constraint_changed`. A changed backing or resolved width
/// reports a breaking `width_changed` there, even on send-only uses. A scalar
/// that no interaction reaches draws neither line.
/// An interface or inline service that was renamed with its frozen number, or
/// moved to another package of its unit, keeps its uses: each of these remote
/// lines is reported at the new side's path.
pub fn diff_refs_with_contexts_partial(
    old: &[&Package],
    new: &[&Package],
    old_context: &[&Package],
    new_context: &[&Package],
    encodings: &[&str],
) -> (DiffReport, Vec<ContextIssue>) {
    diff_refs_with_contexts_partial_in(old, new, old_context, new_context, encodings, false)
}

/// Compares the snapshots for catalog history. The caller supplies every
/// supported encoding.
/// Also includes, at surviving remote consumer paths, the changed podbuf
/// integers and the non-composing compatible changes, so that [`UnitVerdicts::history_verdict`] can attribute them.
pub fn diff_refs_for_catalog_history(
    old: &[&Package],
    new: &[&Package],
    old_context: &[&Package],
    new_context: &[&Package],
    encodings: &[&str],
) -> (DiffReport, Vec<ContextIssue>) {
    diff_refs_with_contexts_partial_in(old, new, old_context, new_context, encodings, true)
}

fn diff_refs_with_contexts_partial_in(
    old: &[&Package],
    new: &[&Package],
    old_context: &[&Package],
    new_context: &[&Package],
    encodings: &[&str],
    include_non_composing: bool,
) -> (DiffReport, Vec<ContextIssue>) {
    let old_scope: Vec<_> = old.iter().chain(old_context).copied().collect();
    let new_scope: Vec<_> = new.iter().chain(new_context).copied().collect();
    let (mut remote, issues) = remote_inline::compare(
        old,
        new,
        &old_scope,
        &new_scope,
        encodings,
        include_non_composing,
    );
    let mut result = diff_refs_scoped(old, new, old_context, new_context, encodings, true);
    result.changes.append(&mut remote);
    (report(result.changes), issues)
}

fn diff_refs_scoped(
    old: &[&Package],
    new: &[&Package],
    old_context: &[&Package],
    new_context: &[&Package],
    encodings: &[&str],
    remote_pass: bool,
) -> DiffReport {
    use std::collections::BTreeMap;

    use ridl_ir::v2::{members_of_unit, unit_of};

    let scope: Vec<&Package> = new.iter().chain(new_context).copied().collect();
    let matching = walk::Matching::new(old, new);
    // The cache keys by package address, so it serves only packages that live
    // for the whole comparison.
    let mut directions = direction::DirectionCache::default();

    let old_by: BTreeMap<&str, &Package> =
        old.iter().map(|pkg| (pkg.name.as_str(), *pkg)).collect();
    let new_by: BTreeMap<&str, &Package> =
        new.iter().map(|pkg| (pkg.name.as_str(), *pkg)).collect();
    // Old packages take precedence over their own context, independently
    // of the new side's definitions.
    let old_scope: Vec<&Package> = old
        .iter()
        .copied()
        .chain(
            old_context
                .iter()
                .copied()
                .filter(|pkg| !old_by.contains_key(pkg.name.as_str())),
        )
        .collect();

    // Each matched pair is walked and classified against its own two snapshots,
    // because the classifier resolves a change's path back into the packages it
    // came from.
    let mut changes = Vec::new();
    for (name, old_pkg) in &old_by {
        match new_by.get(name) {
            Some(new_pkg) => {
                let mut pair = Vec::new();
                walk::walk_packages(old_pkg, new_pkg, &matching, &mut pair);
                let mut pair = walk::fold_strict_enum_appends(pair, old_pkg, new_pkg);
                classify::drop_derived_layout_changes(
                    &mut pair,
                    (old_pkg, &old_scope),
                    (new_pkg, &scope),
                    |package| (old_by.contains_key(package), new_by.contains_key(package)),
                    remote_pass,
                );
                classify_all(
                    &mut pair,
                    old_pkg,
                    new_pkg,
                    &scope,
                    encodings,
                    &mut directions,
                );
                // The encoding rules read the settled verdicts of the pair
                // and the heads of both whole sides, so they run after the
                // walk and the classifier of the pair.
                let mut encoding_changes =
                    walk::podbuf_inline_appends(&pair, old, &old_scope, &scope);
                encoding_changes.append(&mut walk::podbuf_width_changes(&pair, old_pkg, new_pkg));
                encoding_changes.append(&mut walk::flatbuffers_width_changes(
                    &pair, old_pkg, new_pkg,
                ));
                encoding_changes.append(&mut walk::proto3_width_changes(&pair, old_pkg, new_pkg));
                classify_all(
                    &mut encoding_changes,
                    old_pkg,
                    new_pkg,
                    &scope,
                    encodings,
                    &mut directions,
                );
                pair.append(&mut encoding_changes);
                changes.append(&mut pair);
            }
            // A package gone while its unit stays: walked against a package
            // with nothing in it, so that each shape is matched in the unit,
            // retired by the unit, or removed, and each other declaration is
            // removed on its own line.
            None if members_of_unit(unit_of(old_pkg), new).next().is_some() => {
                let gone = Package {
                    name: old_pkg.name.clone(),
                    unit: old_pkg.unit.clone(),
                    ..Default::default()
                };
                let mut pair = Vec::new();
                walk::walk_packages(old_pkg, &gone, &matching, &mut pair);
                classify_all(
                    &mut pair,
                    old_pkg,
                    &gone,
                    &scope,
                    encodings,
                    // `gone` is dropped after this arm and its address can be
                    // reused, so it gets its own cache.
                    &mut Default::default(),
                );
                changes.append(&mut pair);
            }
            // A package present on one side only: the change classifies on its
            // category alone, so the one snapshot stands for both.
            None => {
                let mut pair = Vec::new();
                emit(
                    &mut pair,
                    (*name).to_string(),
                    Category::DeclRemoved,
                    Some(format!("package {name}")),
                    None,
                );
                classify_all(&mut pair, old_pkg, old_pkg, &[], encodings, &mut directions);
                changes.append(&mut pair);
            }
        }
    }
    for (name, new_pkg) in &new_by {
        if !old_by.contains_key(name) {
            let mut pair = Vec::new();
            emit(
                &mut pair,
                (*name).to_string(),
                Category::DeclAdded,
                None,
                Some(format!("package {name}")),
            );
            classify_all(&mut pair, new_pkg, new_pkg, &[], encodings, &mut directions);
            changes.append(&mut pair);
        }
    }
    report(changes)
}

/// Compares two workspaces at the system (rsdl reference §14): the packages by
/// the ridl categories, exactly as [`diff_sets`] does, and — when both sides
/// carry a lowered system — the system's placement and composition changes,
/// which carry no verdict, and its instance number changes, which make the
/// report breaking. A system on one side only is not compared: there is
/// nothing to compare it against.
///
/// `context` is passed to [`diff_sets_in`]. The comparison is judged for no
/// encoding: [`diff_workspaces_with`] with an empty list.
pub fn diff_workspaces(
    old: &[Package],
    old_system: Option<&System>,
    new: &[Package],
    new_system: Option<&System>,
    context: &[Package],
) -> DiffReport {
    diff_workspaces_with(old, old_system, new, new_system, context, &[])
}

/// [`diff_workspaces`], judged for `encodings` ([`diff_refs_with`]).
pub fn diff_workspaces_with(
    old: &[Package],
    old_system: Option<&System>,
    new: &[Package],
    new_system: Option<&System>,
    context: &[Package],
    encodings: &[&str],
) -> DiffReport {
    let old: Vec<&Package> = old.iter().collect();
    let new: Vec<&Package> = new.iter().collect();
    let context: Vec<&Package> = context.iter().collect();
    let mut report = diff_refs_with(&old, &new, &context, encodings);
    if let (Some(old_system), Some(new_system)) = (old_system, new_system) {
        report.system = diff_systems(old_system, new_system);
        if report
            .system
            .iter()
            .any(|change| change.heading == SystemHeading::InstanceNumberChanged)
        {
            report.verdict = Verdict::Breaking;
        }
    }
    report
}

/// Compares workspace packages with independent side contexts and, when both
/// sides carry a system, lists the system changes, of which only an instance
/// number change enters the verdict, as breaking ([`diff_workspaces_with`]).
/// Missing remote evidence is an error for an explicit podbuf comparison.
pub fn diff_workspaces_with_contexts(
    old: &[Package],
    old_system: Option<&System>,
    new: &[Package],
    new_system: Option<&System>,
    old_context: &[Package],
    new_context: &[Package],
    encodings: &[&str],
) -> Result<DiffReport, ContextError> {
    let old: Vec<&Package> = old.iter().collect();
    let new: Vec<&Package> = new.iter().collect();
    let old_context: Vec<&Package> = old_context.iter().collect();
    let new_context: Vec<&Package> = new_context.iter().collect();
    let mut report = diff_refs_with_contexts(&old, &new, &old_context, &new_context, encodings)?;
    if let (Some(old_system), Some(new_system)) = (old_system, new_system) {
        report.system = diff_systems(old_system, new_system);
        if report
            .system
            .iter()
            .any(|change| change.heading == SystemHeading::InstanceNumberChanged)
        {
            report.verdict = Verdict::Breaking;
        }
    }
    Ok(report)
}

/// The stable lowercase word for a verdict — used by both the text and JSON
/// renderers so the two stay in lockstep.
pub(crate) fn verdict_word(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Identical => "identical",
        Verdict::Compatible => "compatible",
        Verdict::Breaking => "breaking",
    }
}

/// The stable snake_case word for a category — the single source of truth for
/// both renderers and for `ridl diff --explain`, which takes a category exactly
/// as the report prints it.
// A new variant must be given a real arm here, not swept into a
// catch-all: rustc forces *an* arm, and the arm its `help:` text
// proposes is `_ =>`, which classifies the new variant silently. The
// two lints below reject a wildcard over `Category` — the first when
// it covers several variants, the second when it covers exactly one,
// which is the case one added variant creates.
#[deny(
    clippy::wildcard_enum_match_arm,
    clippy::match_wildcard_for_single_variants
)]
pub fn category_word(category: Category) -> &'static str {
    match category {
        Category::DeclAdded => "decl_added",
        Category::DeclRemoved => "decl_removed",
        Category::InterfaceRenamed => "interface_renamed",
        Category::InterfaceRetired => "interface_retired",
        Category::InterfaceFrozen => "interface_frozen",
        Category::InterfaceNumberChanged => "interface_number_changed",
        Category::MemberReordered => "member_reordered",
        Category::EnumReordered => "enum_reordered",
        Category::InteractionAppended => "interaction_appended",
        Category::InteractionInserted => "interaction_inserted",
        Category::InteractionReordered => "interaction_reordered",
        Category::InteractionRemoved => "interaction_removed",
        Category::InteractionRetired => "interaction_retired",
        Category::KindChanged => "kind_changed",
        Category::NestedCountRaised => "nested_count_raised",
        Category::NestedCountLowered => "nested_count_lowered",
        Category::NestedMemberRenamed => "nested_member_renamed",
        Category::NestedTargetChanged => "nested_target_changed",
        Category::NestedDepthIntroduced => "nested_depth_introduced",
        Category::PayloadChanged => "payload_changed",
        Category::ReturnChanged => "return_changed",
        Category::ParamsChanged => "params_changed",
        Category::TimingChanged => "timing_changed",
        Category::RpcBoundChanged => "rpc_bound_changed",
        Category::LimitChanged => "limit_changed",
        Category::ContractChanged => "contract_changed",
        Category::InteractionClassChanged => "interaction_class_changed",
        Category::WidthChanged => "width_changed",
        Category::ConstraintChanged => "constraint_changed",
        Category::InitChanged => "init_changed",
        Category::ReservedNameRedeclared => "reserved_name_redeclared",
        Category::ServiceChanged => "service_changed",
        Category::ServiceInterfaceAdded => "service_interface_added",
        Category::ServiceInterfaceRemoved => "service_interface_removed",
        Category::DocOnly => "doc_only",
        Category::VisibilityChanged => "visibility_changed",
        Category::PodbufInlineAppend => "podbuf_inline_append",
        Category::PodbufRemoteInlineGrowth => "podbuf_remote_inline_growth",
        Category::PodbufWidthChange => "podbuf_width_change",
        Category::PodbufStrictEnumAppend => "podbuf_strict_enum_append",
        Category::StrictEnumAppend => "strict_enum_append",
        Category::EnumOpened => "enum_opened",
        Category::EnumClosed => "enum_closed",
        Category::FlatbuffersWidthChange => "flatbuffers_width_change",
        Category::Proto3WidthChange => "proto3_width_change",
    }
}

/// The heading a category's changes are grouped under in the text report, or
/// `None` for a category listed plainly. Five headings exist. "compatible on
/// the wire, visible in source" is for a change that exits 0 but that a
/// consumer sees in its source — an interface renamed on its number changes
/// the generated identity-table names in both wire backends, and an interface
/// leaving a service's set stops the `Service.member` addresses of that
/// interface resolving under the service. "compatible on the wire, may change
/// the catalog hash" is for a change that exits 0 but can change the catalog
/// hash, which a generated face compares with its peer's — a number `ridl
/// lock` froze in place, which always changes it, and an enum or enum-set body
/// reordered, which changes it when an interface reaches the enum or enum set
/// (the hash covers only the declarations an interface reaches). "breaking
/// under podbuf" is for a change whose verdict depends on the encodings the
/// comparison is judged for ([`diff_refs_with`]): it exits 0 unless `podbuf`
/// is among them. "breaking under flatbuffers" follows the same rule for
/// `flatbuffers`, and "breaking under proto3" for `proto3`. Each such
/// category's `--explain` text states its own consequence; the JSON report
/// carries the category word and no heading field.
///
/// Wildcard arms are denied for the reason `category_word` gives.
#[deny(
    clippy::wildcard_enum_match_arm,
    clippy::match_wildcard_for_single_variants
)]
pub fn heading(category: Category) -> Option<&'static str> {
    match category {
        Category::InterfaceRenamed
        | Category::ServiceInterfaceRemoved
        | Category::NestedMemberRenamed
        | Category::NestedDepthIntroduced => Some("compatible on the wire, visible in source"),
        Category::InterfaceFrozen | Category::EnumReordered => {
            Some("compatible on the wire, may change the catalog hash")
        }
        Category::PodbufInlineAppend
        | Category::PodbufRemoteInlineGrowth
        | Category::PodbufWidthChange
        | Category::PodbufStrictEnumAppend => Some("breaking under podbuf"),
        Category::FlatbuffersWidthChange => Some("breaking under flatbuffers"),
        Category::Proto3WidthChange => Some("breaking under proto3"),
        Category::DeclAdded
        | Category::DeclRemoved
        | Category::InterfaceRetired
        | Category::InterfaceNumberChanged
        | Category::MemberReordered
        | Category::InteractionAppended
        | Category::InteractionInserted
        | Category::InteractionReordered
        | Category::InteractionRemoved
        | Category::InteractionRetired
        | Category::KindChanged
        | Category::NestedCountRaised
        | Category::NestedCountLowered
        | Category::NestedTargetChanged
        | Category::PayloadChanged
        | Category::ReturnChanged
        | Category::ParamsChanged
        | Category::TimingChanged
        | Category::RpcBoundChanged
        | Category::LimitChanged
        | Category::ContractChanged
        | Category::InteractionClassChanged
        | Category::WidthChanged
        | Category::ConstraintChanged
        | Category::InitChanged
        | Category::ReservedNameRedeclared
        | Category::ServiceChanged
        | Category::ServiceInterfaceAdded
        | Category::StrictEnumAppend
        | Category::EnumOpened
        | Category::EnumClosed
        | Category::DocOnly
        | Category::VisibilityChanged => None,
    }
}

impl serde::Serialize for Verdict {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(verdict_word(*self))
    }
}

impl serde::Serialize for Category {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(category_word(*self))
    }
}

impl serde::Serialize for Change {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct as _;
        let mut state = serializer.serialize_struct("Change", 5)?;
        state.serialize_field("path", &self.path)?;
        state.serialize_field("category", &self.category)?;
        state.serialize_field("verdict", &self.verdict)?;
        state.serialize_field("before", &self.before)?;
        state.serialize_field("after", &self.after)?;
        state.end()
    }
}

/// Renders a report as a human-readable summary: the report verdict on the
/// first line, then one indented line per change. A change whose category has
/// no [`heading`] is listed first, in report order; then each heading is
/// printed once, as its own line ending in a colon, followed by the changes
/// under it, in report order. Headings come in [`CATEGORIES`] order.
///
/// After the contract changes come the system headings (rsdl reference §14):
/// each heading that has a change on its own line, then one indented line per
/// change under it, in the `path: before -> after` form. Only the instance
/// number heading carries a verdict, printed after it as `(breaking)`.
pub fn render_text(report: &DiffReport) -> String {
    let mut out = String::new();
    out.push_str(verdict_word(report.verdict));
    out.push('\n');
    for change in &report.changes {
        if heading(change.category).is_none() {
            push_change_line(&mut out, change);
        }
    }
    let mut printed: Vec<&'static str> = Vec::new();
    for category in CATEGORIES {
        let Some(title) = heading(category) else {
            continue;
        };
        if printed.contains(&title) {
            continue;
        }
        printed.push(title);
        let mut under = report
            .changes
            .iter()
            .filter(|change| heading(change.category) == Some(title))
            .peekable();
        if under.peek().is_none() {
            continue;
        }
        out.push_str(title);
        out.push_str(":\n");
        for change in under {
            push_change_line(&mut out, change);
        }
    }
    for heading in [
        SystemHeading::PlacementChanged,
        SystemHeading::CompositionChanged,
        SystemHeading::InstanceNumberChanged,
    ] {
        let mut listed = report
            .system
            .iter()
            .filter(|change| change.heading == heading)
            .peekable();
        if listed.peek().is_none() {
            continue;
        }
        out.push_str(system::heading_text(heading));
        if heading == SystemHeading::InstanceNumberChanged {
            out.push_str(" (breaking)");
        }
        out.push('\n');
        for change in listed {
            out.push_str("  ");
            out.push_str(&change.path);
            push_values(&mut out, change.before.as_ref(), change.after.as_ref());
            out.push('\n');
        }
    }
    out
}

/// One change of the text report: `  [verdict] category path`, then
/// `: before -> after` where the sides apply.
fn push_change_line(out: &mut String, change: &Change) {
    out.push_str("  [");
    out.push_str(verdict_word(change.verdict));
    out.push_str("] ");
    out.push_str(category_word(change.category));
    out.push(' ');
    out.push_str(&change.path);
    // An init value can be the value of a string literal, so its backslashes
    // are written as two. The pattern of a regex constant is source text,
    // which is shown as it is.
    let show = |value: &String, pattern: bool| {
        if change.category == Category::InitChanged && !pattern {
            ridl_ir::escape_value(value)
        } else {
            value.clone()
        }
    };
    let (old_pattern, new_pattern) = change.pattern_sides;
    let before = change.before.as_ref().map(|value| show(value, old_pattern));
    let after = change.after.as_ref().map(|value| show(value, new_pattern));
    push_values(out, before.as_ref(), after.as_ref());
    out.push('\n');
}

/// The rendered `before -> after` tail of one change line, shared by contract
/// changes and system changes. A control character of a value is written as an
/// escape, so that the change stays on one line.
fn push_values(out: &mut String, before: Option<&String>, after: Option<&String>) {
    let before = before.map(|value| ridl_ir::escape_controls(value));
    let after = after.map(|value| ridl_ir::escape_controls(value));
    match (before, after) {
        (Some(before), Some(after)) => {
            out.push_str(": ");
            out.push_str(&before);
            out.push_str(" -> ");
            out.push_str(&after);
        }
        (Some(before), None) => {
            out.push_str(": ");
            out.push_str(&before);
            out.push_str(" -> (removed)");
        }
        (None, Some(after)) => {
            out.push_str(": (absent) -> ");
            out.push_str(&after);
        }
        (None, None) => {}
    }
}

/// Renders a report as machine-readable JSON with the stable schema
/// `{"verdict", "changes": [{"path", "category", "verdict", "before",
/// "after"}]}`.
pub fn render_json(report: &DiffReport) -> String {
    #[derive(serde::Serialize)]
    struct JsonSystemChange<'a> {
        path: &'a str,
        before: Option<&'a str>,
        after: Option<&'a str>,
    }

    #[derive(serde::Serialize)]
    struct JsonReport<'a> {
        verdict: Verdict,
        changes: &'a [Change],
        #[serde(skip_serializing_if = "Vec::is_empty")]
        placement_changed: Vec<JsonSystemChange<'a>>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        composition_changed: Vec<JsonSystemChange<'a>>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        instance_number_changed: Vec<JsonSystemChange<'a>>,
    }

    let under = |heading: SystemHeading| -> Vec<JsonSystemChange<'_>> {
        report
            .system
            .iter()
            .filter(|change| change.heading == heading)
            .map(|change| JsonSystemChange {
                path: &change.path,
                before: change.before.as_deref(),
                after: change.after.as_deref(),
            })
            .collect()
    };
    serde_json::to_string_pretty(&JsonReport {
        verdict: report.verdict,
        changes: &report.changes,
        placement_changed: under(SystemHeading::PlacementChanged),
        composition_changed: under(SystemHeading::CompositionChanged),
        instance_number_changed: under(SystemHeading::InstanceNumberChanged),
    })
    .expect("a diff report holds only string-representable values, so serialization cannot fail")
}
