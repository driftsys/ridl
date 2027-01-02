//! `ridl fmt` — the CST-based formatter for typl, ridl and rsdl declarations
//! (general form §5, typl reference §15.2).
//!
//! The formatter parses `text` with [`ridl_syntax::parse`] and rewrites the
//! lossless rowan tree into the canonical tight style. It is:
//!
//! - **CST-based** — it walks the concrete syntax tree, so it sees every token
//!   including trivia (whitespace, comments, doc comments);
//! - **trivia-aware** — comments and doc comments are preserved and re-anchored
//!   to what they precede; an inline trailing comment stays on its line, except
//!   after a machine block and after a separator comma that is on a line of its
//!   own, where it leads the next member (or stays at the end of the body when
//!   no member follows); a lint directive at the end of the first line of a
//!   declaration stays on that line when the declaration is broken over
//!   several lines, so that it keeps its declaration (ADR-0024 decision 2),
//!   while a plain comment there follows the member or the closing delimiter
//!   it trailed;
//! - **total** — every syntactically valid input formats; a file with parse
//!   errors is never reformatted (fmt must not eat broken code, so it returns
//!   [`FormatOutcome::ParseErrors`] untouched);
//! - **idempotent** — `format(format(x)) == format(x)`.
//!
//! # The style, on the record
//!
//! General form §5 fixes the tight `name: Type` colon everywhere and forbids
//! column alignment. This module implements that decision plus the separator
//! and spacing rules the plan lists:
//!
//! - tight `name: Type` (one space after the colon, none before) in every
//!   position — declarations, tuple fields, map types, union arms, enumset
//!   derivation;
//! - one blank line between top-level definitions, none at the start of the
//!   file, exactly one trailing newline; the package line and the imports form
//!   a contiguous header block, then a blank line before the definitions;
//! - newline separators are canonical inside braces — separator commas are
//!   removed, one member per line, two-space indentation, no trailing comma;
//! - constraint spacing `[0.0..250.0 step 0.5]` — no spaces around `..`, single
//!   spaces around `step` and `matches`, tight brackets;
//! - collections `[T; 8]` and `[K: V; 0..32]` — semicolon then space, tight
//!   colon; tuples `(min: Speed, max: Speed)` — comma then space;
//! - initialisers ` = value` spaced on both sides of `=`, likewise enum values
//!   `NAME = 0`.
//! - interfaces use the same brace-body layout; value and callable interactions
//!   have tight type colons, comma-separated parameter lists, spaced fallible
//!   returns and tight stream types and timing annotations;
//! - timing precedes an interaction's attribute block. Inline attributes have
//!   bracket padding and comma separators; predicates force one attribute per
//!   line. Binary expression operators have spaces, prefixes and member access
//!   stay tight, and source parentheses remain. Attribute value lists can break;
//! - inline services reuse interface bodies; named services keep required shape
//!   commas and remove the optional trailing comma. An overlong shape list breaks
//!   after the colon, one shape per line with commas between shapes;
//! - systems, components and distributions use one member per line. Component
//!   keywords and references have single spaces, and declaration and member
//!   attributes share the width rules. An overlong header keeps its opening
//!   brace on the attribute block's closing line. Deployments place their `for`
//!   reference before attributes and nest machine blocks one level down. Machine
//!   bodies use the same member layout, preserving source blank lines between
//!   machines. Comments after machine blocks belong to the deployment body,
//!   whether or not the optional separator comma is present.
//!
//! The pure entry point takes [`FormatOptions`], defaulting to a 100-character
//! code width, measured in Unicode scalar values including indentation. Tuple
//! types, parameter lists and attribute value lists break one item per line,
//! with commas between items. Overlong attribute blocks use the block form;
//! named service shape lists break after the colon. The last breakable construct
//! on an overlong line breaks first; lines are measured again after each break. Nested tuples break
//! only after their enclosing tuple. Trailing comments never cause a break;
//! unbreakable text stays over the limit. `None` disables line breaking.
//! The formatter reads no files or environment.
//! With the default `editorconfig` feature, `FormatOptions::for_path` reads
//! only `max_line_length` from the matching EditorConfig files. An integer sets
//! the width, `off` disables it, and missing, unset, or invalid values use 100.
//! Indentation settings are ignored. The pure entry point still reads no file.
//! The CLI resolves options for each file; the LSP resolves them from the
//! document path and formats the current buffer. Client indentation options
//! remain ignored.
//!
//! # What order is *not* changed
//!
//! Source order is wire identity (typl reference §7.4): a formatter must never
//! change ordinals. This formatter normalises whitespace and separators, and
//! places timing before attributes in an interaction annotation pair (D-4).
//! It never reorders declarations, imports, fields, enum values, or union arms.
//! Input whose first item is not the `package` declaration is a missing-package
//! parse error (FORM-104), so it is returned untouched and never reformatted;
//! the never-reorder guarantee applies to the inputs that do format.
//!
//! # Comments are never dropped
//!
//! Comments and doc comments survive everywhere. At declaration and member
//! boundaries they are re-anchored: a leading comment leads the item it
//! precedes, and an inline trailing comment stays on its line — including a
//! comment on the opening-brace line of a block. Comments after a machine's
//! closing brace belong to the deployment body, with or without a separator
//! comma, and a comment after a separator comma that is on a line of its own
//! leads the next member, or stays at the end of the body when no member
//! follows. A comment embedded *inside* a
//! single-line construct — between the brackets of a constraint or a
//! collection, the parentheses of a tuple, or the tokens of one declaration —
//! cannot be reflowed into the tight style without risking its meaning, so the
//! enclosing construct is emitted verbatim from source instead of being
//! re-synthesised. Inline comments between interaction annotations are an
//! exception: they stay with the preceding annotation when timing moves first.
//! If moving an annotation line comment would consume another trailing comment,
//! the whole member stays verbatim. Line comments retain their newline.
//! This leaves the node structure
//! and the non-trivia token set unchanged, and stays idempotent.
//! The property harness checks all three implemented profiles at widths 100,
//! 60 and 40, comparing node entry and exit, token identity, and comment text.

use ridl_syntax::{
    Profile, SyntaxKind, SyntaxNode,
    ast::{AstNode, SourceFile},
};
use rowan::NodeOrToken;
#[cfg(test)]
use std::collections::HashSet;

mod rendering;

#[cfg(feature = "editorconfig")]
mod editorconfig;

/// Options for the pure formatter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatOptions {
    /// Maximum code characters per line, or `None` for no limit.
    pub max_line_length: Option<usize>,
}

impl Default for FormatOptions {
    fn default() -> Self {
        Self {
            max_line_length: Some(100),
        }
    }
}

/// The outcome of formatting one source text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatOutcome {
    /// The canonical rendering of a syntactically valid input.
    Formatted(String),
    /// The parse diagnostics of a broken input, which is left unformatted.
    ///
    /// The interface returns [`ridl_syntax::SyntaxError`] rather than the coded
    /// `Diagnostic` model (ADR-0004 §5): the diagnostics framework
    /// is not a dependency of this crate yet. The CLI facade maps
    /// each `SyntaxError` — which already carries its stable code — into a
    /// `Diagnostic` at the boundary.
    ParseErrors(Vec<ridl_syntax::SyntaxError>),
}

/// Formats `text` into the canonical tight style, parsing it under `profile`
/// (`Profile::Typl` for a `.typl` file, `Profile::Ridl` for a `.ridl` file,
/// `Profile::Rsdl` for a `.rsdl` file — the formatting rules themselves are
/// profile-independent).
///
/// A syntactically valid input yields [`FormatOutcome::Formatted`]; an input
/// with any parse error yields [`FormatOutcome::ParseErrors`] and is not
/// rewritten.
pub fn format(text: &str, profile: Profile, options: &FormatOptions) -> FormatOutcome {
    let mut parse = ridl_syntax::parse(text, profile);
    if !parse.errors().is_empty() {
        return FormatOutcome::ParseErrors(parse.errors().to_vec());
    }
    if let Some(respelled) = respell_old_match(&parse.syntax()) {
        parse = ridl_syntax::parse(&respelled, profile);
    }
    let Some(file) = SourceFile::cast(parse.syntax()) else {
        // `parse` always roots a `SourceFile`; this arm cannot be reached, but
        // returning the input unchanged is the honest fallback.
        return FormatOutcome::Formatted(text.to_string());
    };
    FormatOutcome::Formatted(format_source_file(&file, options))
}

/// The source with each pattern constraint keyword written `match` changed to
/// `matches`, or `None` when it has none. It runs before the layout, so a
/// constraint that is emitted verbatim because of a comment is rewritten too.
/// This goes when the old spelling is removed (typl reference §17.7).
fn respell_old_match(root: &SyntaxNode) -> Option<String> {
    let mut text = root.text().to_string();
    let old: Vec<_> = root
        .descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|token| token.kind() == SyntaxKind::MatchesKw && token.text() == "match")
        .map(|token| std::ops::Range::<usize>::from(token.text_range()))
        .collect();
    for range in old.iter().rev() {
        text.replace_range(range.clone(), "matches");
    }
    (!old.is_empty()).then_some(text)
}

// --- vertical layout -----------------------------------------------------

/// The role a rendered block plays in its container's vertical spacing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlockKind {
    /// A `package` or `import` line — the contiguous file header.
    Header,
    /// A top-level definition.
    Def,
    /// A member of a brace block (field, reserved entry, enum value, enumset
    /// bit, union arm).
    Member,
    /// A run of comments with no structural node to lead (only ever the last
    /// block of a container).
    CommentOnly,
}

/// One rendered unit of a container: its physical lines plus the spacing
/// metadata the container needs to place blank lines around it.
struct Block {
    kind: BlockKind,
    /// Whether the source had a blank line immediately before this block.
    gap_blank: bool,
    /// The fully-indented physical lines; an empty string is a blank line.
    lines: Vec<String>,
}

/// Formats the whole file: the container laid out at indent zero, joined with
/// exactly one trailing newline and no leading blank line.
fn format_source_file(file: &SourceFile, options: &FormatOptions) -> String {
    let elements: Vec<_> = file.syntax().children_with_tokens().collect();
    let lines = layout_container(&elements, 0, true, options);
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Lays out one container — the source file, or the members between a block's
/// braces — into physical lines.
///
/// The single forward pass folds leading comments into the block of the node
/// they precede, keeps an inline trailing comment on the line of the node it
/// follows, and drops separator commas. Two comments are the exception to the
/// trailing rule: one after a machine block's closing brace, and one after a
/// separator comma on a line of its own; each leads the next member. `is_source_file` selects the vertical
/// spacing policy: the file forces one blank line between definitions, a brace
/// block spaces members only where the source did.
fn layout_container(
    elements: &[SyntaxElement],
    indent: usize,
    is_source_file: bool,
    options: &FormatOptions,
) -> Vec<String> {
    let ind = indent_str(indent);
    let blocks: Vec<Block> = collect_container(elements)
        .into_iter()
        .map(|block| {
            let mut lines = Vec::new();
            for (i, comment) in block.leading.iter().enumerate() {
                if i > 0 && comment.blank_before {
                    lines.push(String::new());
                }
                lines.push(format!("{ind}{}", comment.text));
            }
            if block.blank_before_node {
                lines.push(String::new());
            }
            // The node's first rendered line: a lint directive on the node's
            // first source line stays on that line (ADR-0024 decision 2), so
            // it keeps the declaration it names when the formatter breaks the
            // declaration over several lines. A directive on a line where no
            // declaration starts names nothing; it stays on the node's last
            // line, and the node keeps its source layout, so that the
            // directive still names nothing after formatting.
            let first_line = lines.len();
            if let Some(node) = &block.node {
                if !block.trailing.is_empty()
                    && (block.directive_names_nothing || has_moved_annotation_line_comment(node))
                {
                    lines.push(format!("{ind}{}", node.text()));
                } else {
                    lines.extend(format_element(node, indent, options));
                }
                if let Some(directive) = first_line_directive(node) {
                    pin_to_first_line(&mut lines, first_line, &directive);
                }
            }
            for comment in &block.trailing {
                let at = if is_lint_directive(comment) && !block.directive_names_nothing {
                    first_line
                } else {
                    lines.len().saturating_sub(1)
                };
                if let Some(line) = lines.get_mut(at) {
                    line.push(' ');
                    line.push_str(comment);
                }
            }
            Block {
                kind: block.kind,
                gap_blank: block.gap_blank,
                lines,
            }
        })
        .collect();

    let mut out: Vec<String> = Vec::new();
    for (i, block) in blocks.iter().enumerate() {
        if i > 0 {
            let blanks = blanks_between(is_source_file, &blocks[i - 1], block);
            for _ in 0..blanks {
                out.push(String::new());
            }
        }
        out.extend(block.lines.iter().cloned());
    }
    out
}

/// The lint directive on the first source line of `node`, with its trailing
/// whitespace trimmed, when the node ends that line with one. A directive
/// names the outermost declaration starting on its line (ADR-0024 decision
/// 2), so a directive after a member or an attribute on the declaration's
/// first line moves to the line of the opening brace or bracket, where the
/// declaration still is after formatting. A plain comment there stays with
/// the member or the attribute, as it did before directives existed.
fn first_line_directive(node: &SyntaxNode) -> Option<String> {
    for element in node.descendants_with_tokens() {
        match element {
            NodeOrToken::Token(token) if token.kind() == SyntaxKind::LineComment => {
                let text = token.text().trim_end();
                return is_lint_directive(text).then(|| text.to_string());
            }
            NodeOrToken::Token(token) if line_breaks(token.text()) > 0 => return None,
            _ => {}
        }
    }
    None
}

/// The byte offset where a line comment starts in `line`, one physical line of
/// verbatim text, outside a string literal and outside a block comment.
/// `in_block` says whether the line starts inside a block comment that an
/// earlier line opened, and is left as the line ends. The renderers leave such
/// a comment out of the line's code width, as they do a trailing comment, so a
/// declaration kept verbatim because of a comment is broken the same as one
/// without it.
fn line_comment_start(line: &str, in_block: &mut bool) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut in_string = false;
    if *in_block {
        i = line.find("*/")? + 2;
        *in_block = false;
    }
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if in_string => i += 1,
            b'"' => in_string = !in_string,
            b'/' if !in_string && bytes.get(i + 1) == Some(&b'/') => return Some(i),
            b'/' if !in_string && bytes.get(i + 1) == Some(&b'*') => {
                match line[i + 2..].find("*/") {
                    Some(end) => i += end + 4,
                    None => {
                        *in_block = true;
                        return None;
                    }
                }
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Whether a line comment's text is a lint directive: `//`, optional
/// whitespace, then `lint:` (ADR-0024 decision 2).
fn is_lint_directive(comment: &str) -> bool {
    comment
        .strip_prefix("//")
        .is_some_and(|rest| rest.trim_start().starts_with("lint:"))
}

/// Whether the source text of `node` spans more than one line.
fn spans_lines(node: &SyntaxNode) -> bool {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .any(|token| line_breaks(token.text()) > 0)
}

/// Moves `comment` from a line after `lines[first]` to the end of
/// `lines[first]`. A line that holds only the comment is removed; a line that
/// ends with it keeps its code. The lines are unchanged when the comment is on
/// `lines[first]` already, or on none of the later lines.
fn pin_to_first_line(lines: &mut Vec<String>, first: usize, comment: &str) {
    // The comment is the first line comment of the node, so when the first
    // line ends with its text the comment is there already, and otherwise the
    // first later line that ends with its text holds it: no earlier line can
    // end with a line comment's text, since a string literal ends with a quote
    // and a block comment with `*/`.
    if lines
        .get(first)
        .is_some_and(|line| line.trim_end().ends_with(comment))
    {
        return;
    }
    let Some(index) = lines
        .iter()
        .skip(first + 1)
        .position(|line| line.trim_end().ends_with(comment))
    else {
        return;
    };
    let index = first + 1 + index;
    if lines[index].trim() == comment {
        lines.remove(index);
    } else {
        let line = &mut lines[index];
        let end = line.trim_end().len() - comment.len();
        line.truncate(line[..end].trim_end().len());
    }
    lines[first].push(' ');
    lines[first].push_str(comment);
}

/// One source container unit before its node is rendered. Attribute bodies and
/// brace bodies share this collector, including leading and trailing comments.
/// Comments after a machine block belong to the deployment body, including
/// when the optional separator is absent, and a comment after a separator comma
/// on a line of its own leads the next member; neither trails the node before
/// it.
struct ContainerBlock {
    kind: BlockKind,
    gap_blank: bool,
    leading: Vec<PendingComment>,
    blank_before_node: bool,
    node: Option<SyntaxNode>,
    trailing: Vec<String>,
    /// A lint directive in `trailing` is on a source line where no block
    /// starts, so it names no declaration.
    directive_names_nothing: bool,
}

fn collect_container(elements: &[SyntaxElement]) -> Vec<ContainerBlock> {
    let mut blocks: Vec<ContainerBlock> = Vec::new();
    let mut pending: Vec<PendingComment> = Vec::new();
    let mut nl_run = 0usize;
    let mut can_trail = false;
    // The first block of the current source line: a lint directive after a
    // later block of the line trails this one, the outermost declaration
    // starting on the directive's line (ADR-0024 decision 2), including after
    // a machine block. When no block starts on the line, because the last
    // block or a block comment spans lines, the directive trails the last
    // block: it names nothing, and leading the next member would make it
    // name that member.
    let mut line_first: Option<usize> = None;
    for element in elements {
        match element {
            NodeOrToken::Token(token) if token.kind() == SyntaxKind::Whitespace => {
                let breaks = line_breaks(token.text());
                nl_run += breaks;
                if breaks > 0 {
                    line_first = None;
                }
            }
            NodeOrToken::Token(token) if is_comment(token.kind()) => {
                let text = token.text().trim_end().to_string();
                let trails = if nl_run > 0 || !pending.is_empty() {
                    None
                } else if token.kind() == SyntaxKind::LineComment && is_lint_directive(&text) {
                    line_first.or_else(|| {
                        let last = blocks.len().checked_sub(1)?;
                        blocks[last].directive_names_nothing = true;
                        Some(last)
                    })
                } else if can_trail {
                    blocks.len().checked_sub(1)
                } else {
                    None
                };
                if let Some(index) = trails {
                    blocks[index].trailing.push(text);
                } else if nl_run == 0
                    && token.kind() == SyntaxKind::LineComment
                    && is_lint_directive(&text)
                    && let Some(last) = pending.last_mut()
                {
                    // A directive on the line of a pending comment names
                    // nothing; on its own line it would name the next
                    // member, so it stays on that comment's line.
                    last.text.push(' ');
                    last.text.push_str(&text);
                } else {
                    pending.push(PendingComment {
                        blank_before: nl_run >= 2,
                        text,
                    });
                    can_trail = false;
                }
                if line_breaks(token.text()) > 0 {
                    line_first = None;
                }
                nl_run = 0;
            }
            NodeOrToken::Token(token) if token.kind() == SyntaxKind::Comma => {
                if nl_run > 0 {
                    can_trail = false;
                }
                // A separator line is not a blank line. Retain an existing
                // source blank line without attaching later comments backward.
                nl_run = if nl_run >= 2 { 2 } else { 0 };
            }
            NodeOrToken::Node(node) => {
                let gap_blank = pending.first().map_or(nl_run >= 2, |c| c.blank_before);
                let blank_before_node = !pending.is_empty() && nl_run >= 2;
                blocks.push(ContainerBlock {
                    kind: block_kind(node.kind()),
                    gap_blank,
                    leading: std::mem::take(&mut pending),
                    blank_before_node,
                    node: Some(node.clone()),
                    trailing: Vec::new(),
                    directive_names_nothing: false,
                });
                // A node that spans lines ends on a later line, where no
                // block has started yet.
                line_first = if spans_lines(node) {
                    None
                } else {
                    line_first.or(Some(blocks.len() - 1))
                };
                nl_run = 0;
                can_trail = node.kind() != SyntaxKind::MachineDef;
            }
            _ => nl_run = 0,
        }
    }
    if !pending.is_empty() {
        blocks.push(ContainerBlock {
            kind: BlockKind::CommentOnly,
            gap_blank: pending[0].blank_before,
            leading: pending,
            blank_before_node: false,
            node: None,
            trailing: Vec::new(),
            directive_names_nothing: false,
        });
    }
    blocks
}

/// A comment waiting to lead the next node, with whether the source placed a
/// blank line before it.
struct PendingComment {
    blank_before: bool,
    text: String,
}

/// The number of blank lines to place between two adjacent blocks.
fn blanks_between(is_source_file: bool, prev: &Block, cur: &Block) -> usize {
    if is_source_file {
        if prev.kind == BlockKind::Header && cur.kind == BlockKind::Header {
            // The package line and the imports form one contiguous header.
            0
        } else if cur.kind == BlockKind::CommentOnly {
            usize::from(cur.gap_blank)
        } else {
            // One blank line between every pair of top-level definitions.
            1
        }
    } else {
        // Inside a brace block a blank line appears only where the source had
        // one; members are already one per line.
        usize::from(cur.gap_blank)
    }
}

/// The vertical role of a container child by its node kind.
fn block_kind(kind: SyntaxKind) -> BlockKind {
    match kind {
        SyntaxKind::PackageDecl | SyntaxKind::Import => BlockKind::Header,
        SyntaxKind::TypeDef
        | SyntaxKind::ConstDef
        | SyntaxKind::StructDef
        | SyntaxKind::EnumDef
        | SyntaxKind::EnumSetDef
        | SyntaxKind::UnionDef
        | SyntaxKind::InterfaceDef
        | SyntaxKind::ServiceDef
        | SyntaxKind::SystemDef
        | SyntaxKind::ComponentDef
        | SyntaxKind::DistributionDef
        | SyntaxKind::DeploymentDef => BlockKind::Def,
        _ => BlockKind::Member,
    }
}

// --- element dispatch ----------------------------------------------------

type SyntaxElement = NodeOrToken<SyntaxNode, ridl_syntax::SyntaxToken>;

/// Formats one structural node into its physical lines, indented at `indent`.
fn format_element(node: &SyntaxNode, indent: usize, options: &FormatOptions) -> Vec<String> {
    let ind = indent_str(indent);
    let line = |s: String| vec![format!("{ind}{s}")];
    // A comment wedged directly among a single-line element's own tokens (for
    // example between a field name and its colon) would be dropped by the
    // token-stitching synthesis; emit the whole element verbatim so no comment
    // is ever lost. Inline comments between interaction annotations travel with
    // their preceding annotation when timing moves first. Brace-block definitions
    // are excluded: their direct comments are the between-member comments that
    // `layout_container` places,
    // and their header-region comments are handled by `format_block_def`.
    if is_single_line_element(node)
        && (has_direct_comment(node) && !has_only_inline_annotation_comments(node)
            || has_comment_in_type_or_field_init(node))
    {
        return vec![format!("{ind}{}", node.text())];
    }
    match node.kind() {
        SyntaxKind::PackageDecl => line(format!(
            "package {}",
            child_tight(node, SyntaxKind::QualifiedName)
        )),
        SyntaxKind::Import => line(format_import(node)),
        SyntaxKind::TypeDef => line(format_type_def(node)),
        SyntaxKind::ConstDef => line(format_const_def(node)),
        SyntaxKind::EnumSetDef => {
            if has_token(node, SyntaxKind::LBrace) {
                format_block_def(node, indent, "enumset", options)
            } else {
                line(format_enumset_derived(node))
            }
        }
        SyntaxKind::StructDef => format_block_def(node, indent, "struct", options),
        SyntaxKind::EnumDef => format_block_def(node, indent, "enum", options),
        SyntaxKind::UnionDef => format_block_def(node, indent, "union", options),
        SyntaxKind::InterfaceDef => format_block_def(node, indent, "interface", options),
        SyntaxKind::ServiceDef if has_token(node, SyntaxKind::LBrace) => {
            format_block_def(node, indent, "service", options)
        }
        SyntaxKind::ServiceDef => render_layout(&format_named_service(node), indent, options),
        SyntaxKind::SignalDef
        | SyntaxKind::EventDef
        | SyntaxKind::FixedDef
        | SyntaxKind::CommandDef
        | SyntaxKind::QueryDef => render_layout(&format_interaction(node), indent, options),
        SyntaxKind::NestedMemberDef => render_layout(&format_nested_member(node), indent, options),
        SyntaxKind::SystemDef => format_block_def(node, indent, "system", options),
        SyntaxKind::ComponentDef => format_block_def(node, indent, "component", options),
        SyntaxKind::DistributionDef => format_block_def(node, indent, "distribution", options),
        SyntaxKind::DeploymentDef => format_block_def(node, indent, "deployment", options),
        SyntaxKind::MachineDef => format_block_def(node, indent, "machine", options),
        SyntaxKind::MemberLine | SyntaxKind::ComponentLine => {
            render_layout(&format_rsdl_line(node), indent, options)
        }
        SyntaxKind::AttrBlock => render_layout(&format_attr_block(node), indent, options),
        SyntaxKind::FieldDef => render_layout(&format_field_def(node), indent, options),
        SyntaxKind::ReservedEntry => line(format_reserved_entry(node)),
        SyntaxKind::EnumValue | SyntaxKind::EnumSetBit => line(format_value_assignment(node)),
        SyntaxKind::UnionArm => line(format_union_arm(node)),
        // Preserve nodes without a layout rule so their source remains lossless.
        _ => line(node.text().to_string()),
    }
}

// --- single-line definitions --------------------------------------------

fn format_import(node: &SyntaxNode) -> String {
    let mut out = format!("import {}", child_tight(node, SyntaxKind::QualifiedName));
    if let Some(alias) = child_node(node, SyntaxKind::Name) {
        out.push_str(" as ");
        out.push_str(&tight_text(&alias));
    }
    out
}

fn format_type_def(node: &SyntaxNode) -> String {
    let mut out = format!(
        "{}type {}: {}",
        modifiers_prefix(node),
        child_tight(node, SyntaxKind::Name),
        format_backing(node),
    );
    if let Some(constraint) = child_node(node, SyntaxKind::Constraint) {
        out.push(' ');
        out.push_str(&format_constraint(&constraint));
    }
    if let Some(init) = child_node(node, SyntaxKind::InitValue)
        && let Some(literal) = child_node(&init, SyntaxKind::Literal)
    {
        out.push_str(" = ");
        out.push_str(&tight_text(&literal));
    }
    out
}

/// The backing of a `type` — a primitive keyword or a tight UCUM expression.
fn format_backing(node: &SyntaxNode) -> String {
    if let Some(primitive) = child_node(node, SyntaxKind::PrimitiveType) {
        primitive_keyword(&primitive)
    } else if let Some(unit) = child_node(node, SyntaxKind::UnitExpr) {
        tight_text(&unit)
    } else {
        String::new()
    }
}

fn format_const_def(node: &SyntaxNode) -> String {
    let mut out = format!(
        "{}const {}",
        modifiers_prefix(node),
        child_tight(node, SyntaxKind::Name)
    );
    if let Some(type_ref) = child_node(node, SyntaxKind::PathType) {
        out.push_str(": ");
        out.push_str(&tight_text(&type_ref));
    }
    out.push_str(" = ");
    if let Some(literal) = child_node(node, SyntaxKind::Literal) {
        out.push_str(&tight_text(&literal));
    }
    out
}

fn format_enumset_derived(node: &SyntaxNode) -> String {
    format!(
        "{}enumset {}: {}",
        modifiers_prefix(node),
        child_tight(node, SyntaxKind::Name),
        child_tight(node, SyntaxKind::PathType),
    )
}

// --- brace-block definitions --------------------------------------------

/// Formats a brace-body declaration: `struct`, `enum`, `union`, standalone
/// `enumset`, `interface`, inline `service`, `system`, `component`,
/// `distribution`, `deployment` or nested `machine`. Renders the header,
/// the members at the next indent, and the closing brace. An empty
/// body renders as `{}` on the header line. A comment on the opening-brace line
/// stays on that line; a comment in the header region is preserved verbatim.
fn format_block_def(
    node: &SyntaxNode,
    indent: usize,
    keyword: &str,
    options: &FormatOptions,
) -> Vec<String> {
    let ind = indent_str(indent);
    let header_prefix = block_header_prefix(node, keyword);
    let brace_separator = match &header_prefix {
        Layout::Text(text) if text.ends_with('\n') => ind.as_str(),
        _ => " ",
    };
    let mut header = vec![header_prefix, Layout::Text(brace_separator.into())];
    let all_members = elements_between_braces(node);
    let (brace_comment, members) = split_brace_line_comment(&all_members);
    let member_lines = layout_container(members, indent + 1, false, options);

    if member_lines.is_empty() && brace_comment.is_none() {
        header.push(Layout::Text("{}".into()));
        return render_layout(&Layout::Concat(header), indent, options);
    }

    header.push(Layout::Text("{".into()));
    if let Some(comment) = brace_comment {
        header.push(Layout::TrailingComment(comment));
    }
    let mut out = render_layout(&Layout::Concat(header), indent, options);
    out.extend(member_lines);
    out.push(format!("{ind}}}"));
    out
}

/// The header layout before the opening brace, including header attributes.
/// A direct header comment keeps the region verbatim; attributes otherwise
/// expose their break positions to the same renderer as member attributes.
fn block_header_prefix(node: &SyntaxNode, keyword: &str) -> Layout {
    let mut verbatim = String::new();
    let mut has_comment = false;
    let mut ends_in_line_comment = false;
    for element in node.children_with_tokens() {
        match element {
            NodeOrToken::Token(t) if t.kind() == SyntaxKind::LBrace => break,
            NodeOrToken::Token(t) => {
                has_comment |= is_comment(t.kind());
                if t.kind() != SyntaxKind::Whitespace {
                    ends_in_line_comment = is_line_comment(&t);
                }
                verbatim.push_str(t.text());
            }
            NodeOrToken::Node(n) => {
                ends_in_line_comment = false;
                verbatim.push_str(&n.text().to_string());
            }
        }
    }
    if has_comment {
        let mut header = verbatim.trim_end().to_string();
        if ends_in_line_comment {
            header.push('\n');
        }
        Layout::Text(header)
    } else {
        let mut parts = vec![Layout::Text(format!(
            "{}{keyword} {}",
            modifiers_prefix(node),
            child_tight(
                node,
                if node.kind() == SyntaxKind::ServiceDef {
                    SyntaxKind::DottedName
                } else {
                    SyntaxKind::Name
                }
            )
        ))];
        if node.kind() == SyntaxKind::DeploymentDef {
            parts.push(Layout::Text(" for ".into()));
            parts.push(Layout::Text(
                child_node(node, SyntaxKind::Reference)
                    .map(|reference| reference_text(&reference))
                    .unwrap_or_default(),
            ));
        }
        if let Some(attributes) = child_node(node, SyntaxKind::AttrBlock) {
            parts.push(Layout::Text(" ".into()));
            parts.push(format_attr_block(&attributes));
        }
        Layout::Concat(parts)
    }
}

/// A component keyword and reference, or a bare member reference, followed by
/// the shared attribute layout. Commented references retain their own text.
fn format_rsdl_line(node: &SyntaxNode) -> Layout {
    let mut parts = Vec::new();
    if node.kind() == SyntaxKind::ComponentLine {
        let keyword = node
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|token| matches!(token.kind(), SyntaxKind::OffersKw | SyntaxKind::RequiresKw))
            .map(|token| token.text().to_string())
            .unwrap_or_default();
        parts.push(Layout::Text(format!("{keyword} ")));
    }
    if let Some(reference) = child_node(node, SyntaxKind::Reference) {
        parts.push(Layout::Text(reference_text(&reference)));
    }
    if let Some(attributes) = child_node(node, SyntaxKind::AttrBlock) {
        parts.push(Layout::Text(" ".into()));
        parts.push(format_attr_block(&attributes));
    }
    Layout::Concat(parts)
}

/// Tight references share one comment-preserving fallback in headers and bodies.
fn reference_text(reference: &SyntaxNode) -> String {
    if contains_comment(reference) {
        reference.text().to_string()
    } else {
        tight_text(reference)
    }
}

/// Splits off a comment that sits on the opening-brace line — before the first
/// newline — so it can stay on that line rather than move above the first
/// member. Returns the comment text and the remaining member elements.
fn split_brace_line_comment(elements: &[SyntaxElement]) -> (Option<String>, &[SyntaxElement]) {
    let mut i = 0;
    while let Some(element) = elements.get(i) {
        match element {
            NodeOrToken::Token(t) if t.kind() == SyntaxKind::Whitespace => {
                if line_breaks(t.text()) > 0 {
                    break;
                }
                i += 1;
            }
            NodeOrToken::Token(t) if is_comment(t.kind()) => {
                return (Some(t.text().trim_end().to_string()), &elements[i + 1..]);
            }
            _ => break,
        }
    }
    (None, elements)
}

/// The container children strictly between the block's first `{` and its
/// closing `}` — member nodes, separator commas, and trivia.
fn elements_between_braces(node: &SyntaxNode) -> Vec<SyntaxElement> {
    elements_between_delimiters(node, SyntaxKind::LBrace, SyntaxKind::RBrace)
}

fn elements_between_delimiters(
    node: &SyntaxNode,
    open: SyntaxKind,
    close: SyntaxKind,
) -> Vec<SyntaxElement> {
    let mut out = Vec::new();
    let mut inside = false;
    for element in node.children_with_tokens() {
        match &element {
            NodeOrToken::Token(t) if t.kind() == open && !inside => inside = true,
            NodeOrToken::Token(t) if t.kind() == close => break,
            _ if inside => out.push(element),
            _ => {}
        }
    }
    out
}

// --- members -------------------------------------------------------------

fn format_field_def(node: &SyntaxNode) -> Layout {
    let mut parts = vec![
        Layout::Text(format!("{}: ", child_tight(node, SyntaxKind::Name))),
        field_type(node),
    ];
    if let Some(init) = child_node(node, SyntaxKind::InitValue)
        && let Some(literal) = child_node(&init, SyntaxKind::Literal)
    {
        parts.push(Layout::Text(format!(" = {}", tight_text(&literal))));
    }
    Layout::Concat(parts)
}

fn format_reserved_entry(node: &SyntaxNode) -> String {
    let target = child_node(node, SyntaxKind::Name)
        .or_else(|| child_node(node, SyntaxKind::Literal))
        .map(|n| tight_text(&n))
        .unwrap_or_default();
    format!("reserved {target}")
}

fn format_value_assignment(node: &SyntaxNode) -> String {
    let value = child_node(node, SyntaxKind::Literal)
        .map(|n| tight_text(&n))
        .unwrap_or_default();
    format!("{} = {value}", child_tight(node, SyntaxKind::Name))
}

fn format_union_arm(node: &SyntaxNode) -> String {
    format!(
        "{}: {}",
        child_tight(node, SyntaxKind::Name),
        child_tight(node, SyntaxKind::PathType),
    )
}

// --- named services ------------------------------------------------------

fn format_named_service(node: &SyntaxNode) -> Layout {
    if contains_comment(node) {
        return Layout::Text(node.text().to_string());
    }
    Layout::Concat(vec![
        Layout::Text(format!(
            "service {}:",
            child_tight(node, SyntaxKind::DottedName)
        )),
        Layout::Shapes(
            node.children()
                .filter(|child| child.kind() == SyntaxKind::PathType)
                .map(|shape| tight_text(&shape))
                .collect(),
        ),
    ])
}

// --- interface members ---------------------------------------------------

/// The value or callable member, with timing before attributes. Each parser
/// accepted slot is retained, including slots narrowed by the checker.
fn format_interaction(node: &SyntaxNode) -> Layout {
    let (keyword, callable) = match node.kind() {
        SyntaxKind::SignalDef => ("signal", false),
        SyntaxKind::EventDef => ("event", false),
        SyntaxKind::FixedDef => ("fixed", false),
        SyntaxKind::CommandDef => ("command", true),
        SyntaxKind::QueryDef => ("query", true),
        _ => return Layout::Text(node.text().to_string()),
    };
    let mut parts = vec![Layout::Text(format!(
        "{keyword} {}",
        child_tight(node, SyntaxKind::Name)
    ))];
    if callable {
        if let Some(params) = child_node(node, SyntaxKind::ParamList) {
            parts.push(format_param_list(&params));
        }
        if let Some(result) = child_node(node, SyntaxKind::ReturnType) {
            parts.push(Layout::Text(": ".into()));
            parts.push(format_return_type(&result));
        }
    } else {
        parts.push(Layout::Text(": ".into()));
        parts.push(field_type(node));
    }
    if let Some(init) = child_node(node, SyntaxKind::InitValue) {
        if contains_comment(&init) {
            parts.push(Layout::Text(format!(" {}", init.text())));
        } else if let Some(literal) = child_node(&init, SyntaxKind::Literal) {
            parts.push(Layout::Text(format!(" = {}", tight_text(&literal))));
        }
    }
    if let Some(timing) = child_node(node, SyntaxKind::Timing) {
        parts.push(Layout::Text(format!(" {}", tight_text(&timing))));
        parts.extend(annotation_comments(node, SyntaxKind::Timing, false));
    }
    if let Some(attrs) = child_node(node, SyntaxKind::AttrBlock) {
        if !matches!(parts.last(), Some(Layout::LineBreak)) {
            parts.push(Layout::Text(" ".into()));
        }
        parts.push(format_attr_block(&attrs));
        parts.extend(annotation_comments(node, SyntaxKind::AttrBlock, true));
    }
    Layout::Concat(parts)
}

/// A nested interface member: `name : Type`, with the timing and the
/// attribute block that the parser accepted retained, so a source that the
/// checker refuses (RIDL-161) still formats without loss.
fn format_nested_member(node: &SyntaxNode) -> Layout {
    let mut parts = vec![
        Layout::Text(format!("{} : ", child_tight(node, SyntaxKind::Name))),
        field_type(node),
    ];
    if let Some(timing) = child_node(node, SyntaxKind::Timing) {
        parts.push(Layout::Text(format!(" {}", tight_text(&timing))));
    }
    if let Some(attrs) = child_node(node, SyntaxKind::AttrBlock) {
        parts.push(Layout::Text(" ".into()));
        parts.push(format_attr_block(&attrs));
    }
    Layout::Concat(parts)
}

/// Inline comments between annotations belong to the preceding annotation.
/// Other direct comments retain the existing whole-member verbatim path.
fn has_only_inline_annotation_comments(node: &SyntaxNode) -> bool {
    if !matches!(
        node.kind(),
        SyntaxKind::SignalDef
            | SyntaxKind::EventDef
            | SyntaxKind::FixedDef
            | SyntaxKind::CommandDef
            | SyntaxKind::QueryDef
    ) || child_node(node, SyntaxKind::Timing).is_none()
        || child_node(node, SyntaxKind::AttrBlock).is_none()
    {
        return false;
    }
    let mut owner = None;
    let mut inline = false;
    for element in node.children_with_tokens() {
        match element {
            NodeOrToken::Node(child) => {
                owner = Some(child.kind());
                inline = true;
            }
            NodeOrToken::Token(token) if is_comment(token.kind()) => {
                if !inline
                    || comment_breaks_line(token.text())
                    || !matches!(owner, Some(SyntaxKind::Timing | SyntaxKind::AttrBlock))
                {
                    return false;
                }
            }
            NodeOrToken::Token(token) if line_breaks(token.text()) > 0 => inline = false,
            _ => {}
        }
    }
    true
}

/// Moving an attribute's line comment past timing would consume any later
/// trailing comment. The container retains this whole member when one exists.
fn has_moved_annotation_line_comment(node: &SyntaxNode) -> bool {
    if !has_only_inline_annotation_comments(node) {
        return false;
    }
    let mut owner = None;
    for element in node.children_with_tokens() {
        match element {
            NodeOrToken::Node(child) if child.kind() == SyntaxKind::Timing => return false,
            NodeOrToken::Node(child) => owner = Some(child.kind()),
            NodeOrToken::Token(token)
                if owner == Some(SyntaxKind::AttrBlock) && is_line_comment(&token) =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

fn annotation_comments(node: &SyntaxNode, annotation: SyntaxKind, trailing: bool) -> Vec<Layout> {
    let mut owner = None;
    let mut comments = Vec::new();
    for element in node.children_with_tokens() {
        match element {
            NodeOrToken::Node(child) => owner = Some(child.kind()),
            NodeOrToken::Token(token) if owner == Some(annotation) && is_comment(token.kind()) => {
                let text = token.text().trim_end().to_string();
                comments.push(if trailing || is_line_comment(&token) {
                    Layout::TrailingComment(text)
                } else {
                    Layout::Text(format!(" {text}"))
                });
                if !trailing && is_line_comment(&token) {
                    comments.push(Layout::LineBreak);
                }
            }
            _ => {}
        }
    }
    comments
}

fn format_param_list(node: &SyntaxNode) -> Layout {
    if contains_comment(node) {
        return Layout::Text(node.text().to_string());
    }
    Layout::Tuple(
        node.children()
            .filter(|n| n.kind() == SyntaxKind::Param)
            .map(|param| {
                Layout::Concat(vec![
                    Layout::Text(format!("{}: ", child_tight(&param, SyntaxKind::Name))),
                    field_type(&param),
                ])
            })
            .collect(),
    )
}

fn format_return_type(node: &SyntaxNode) -> Layout {
    if contains_comment(node) {
        return Layout::Text(node.text().to_string());
    }
    if let Some(fallible) = child_node(node, SyntaxKind::FallibleType) {
        let mut parts = Vec::new();
        for (index, path) in fallible.children().enumerate() {
            if index > 0 {
                parts.push(Layout::Text(" | ".into()));
            }
            parts.push(Layout::Text(tight_text(&path)));
        }
        Layout::Concat(parts)
    } else {
        field_type(node)
    }
}

// --- attributes and predicate expressions --------------------------------

fn format_attr_block(node: &SyntaxNode) -> Layout {
    let force_block = node.children().any(|attr| {
        has_token(&attr, SyntaxKind::RequireKw) || has_token(&attr, SyntaxKind::EnsureKw)
    });
    if !force_block && contains_comment(node) {
        return Layout::Text(node.text().to_string());
    }
    let elements = elements_between_delimiters(node, SyntaxKind::LBracket, SyntaxKind::RBracket);
    let blocks = collect_container(&elements)
        .into_iter()
        .map(|block| AttributeLayout {
            gap_blank: block.gap_blank,
            leading: block.leading,
            blank_before_node: block.blank_before_node,
            layout: block.node.as_ref().map(format_attribute),
            trailing: block.trailing,
        })
        .collect();
    Layout::Attributes {
        blocks,
        force_block,
    }
}

fn format_attribute(node: &SyntaxNode) -> Layout {
    if contains_comment(node) {
        return Layout::Text(node.text().to_string());
    }
    if has_token(node, SyntaxKind::RequireKw) || has_token(node, SyntaxKind::EnsureKw) {
        let keyword = if has_token(node, SyntaxKind::RequireKw) {
            "require"
        } else {
            "ensure"
        };
        let expr = node
            .children()
            .next()
            .map(|n| format_expr(&n))
            .unwrap_or_default();
        return Layout::Text(format!("{keyword} {expr}"));
    }
    let key = node
        .children()
        .filter(|n| n.kind() == SyntaxKind::Name)
        .map(|n| tight_text(&n))
        .collect::<Vec<_>>()
        .join(".");
    match child_node(node, SyntaxKind::AttrValue) {
        Some(value) => Layout::Concat(vec![
            Layout::Text(format!("{key} = ")),
            format_attr_value(&value),
        ]),
        None => Layout::Text(key),
    }
}

fn format_attr_value(node: &SyntaxNode) -> Layout {
    if contains_comment(node) {
        return Layout::Text(node.text().to_string());
    }
    if has_token(node, SyntaxKind::LParen) {
        Layout::Tuple(
            node.children()
                .filter(|n| n.kind() == SyntaxKind::AttrValue)
                .map(|n| format_attr_value(&n))
                .collect(),
        )
    } else {
        Layout::Text(tight_text(node))
    }
}

/// Synthesize only spacing: every source expression node and parenthesis stays.
fn format_expr(node: &SyntaxNode) -> String {
    match node.kind() {
        SyntaxKind::BinaryExpr => {
            let mut children = node.children();
            let left = children.next().map(|n| format_expr(&n)).unwrap_or_default();
            let right = children.next().map(|n| format_expr(&n)).unwrap_or_default();
            let operator = node
                .children_with_tokens()
                .filter_map(NodeOrToken::into_token)
                .find(|t| !t.kind().is_trivia())
                .map(|t| t.text().to_string())
                .unwrap_or_default();
            format!("{left} {operator} {right}")
        }
        SyntaxKind::PrefixExpr => {
            let operator = node
                .children_with_tokens()
                .filter_map(NodeOrToken::into_token)
                .find(|t| !t.kind().is_trivia())
                .map(|t| t.text().to_string())
                .unwrap_or_default();
            let operand = node
                .children()
                .next()
                .map(|n| format_expr(&n))
                .unwrap_or_default();
            format!("{operator}{operand}")
        }
        SyntaxKind::MemberExpr => {
            let left = node
                .children()
                .next()
                .map(|n| format_expr(&n))
                .unwrap_or_default();
            let member = node
                .children_with_tokens()
                .filter_map(NodeOrToken::into_token)
                .find(|t| t.kind() == SyntaxKind::Ident)
                .map(|t| t.text().to_string())
                .unwrap_or_default();
            format!("{left}.{member}")
        }
        SyntaxKind::ParenExpr => {
            let inner = node
                .children()
                .next()
                .map(|n| format_expr(&n))
                .unwrap_or_default();
            format!("({inner})")
        }
        _ => tight_text(node),
    }
}

// --- field types ---------------------------------------------------------

/// The first field-type child of `node`, with tuple break positions retained.
fn field_type(node: &SyntaxNode) -> Layout {
    node.children()
        .find(|c| is_field_type(c.kind()))
        .map(|c| format_field_type(&c))
        .unwrap_or_else(|| Layout::Text(String::new()))
}

fn is_field_type(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::PathType
            | SyntaxKind::PrimitiveType
            | SyntaxKind::TupleType
            | SyntaxKind::ArrayType
            | SyntaxKind::MapType
            | SyntaxKind::OptionalType
            | SyntaxKind::StreamType
    )
}

/// A canonical text fragment, concatenation, or breakable tuple, attribute
/// block, or service shape list. Text also carries verbatim constructs.
enum Layout {
    Text(String),
    TrailingComment(String),
    LineBreak,
    Concat(Vec<Layout>),
    Tuple(Vec<Layout>),
    Shapes(Vec<String>),
    Attributes {
        blocks: Vec<AttributeLayout>,
        force_block: bool,
    },
}

struct AttributeLayout {
    gap_blank: bool,
    leading: Vec<PendingComment>,
    blank_before_node: bool,
    layout: Option<Layout>,
    trailing: Vec<String>,
}

/// Count collection accesses in tests, including a scan substituted for a lookup.
#[cfg(test)]
#[derive(Default)]
struct CandidateIndex {
    lines: Vec<Option<usize>>,
    probes: std::cell::Cell<usize>,
}

#[cfg(test)]
impl CandidateIndex {
    fn resize(&mut self, len: usize, value: Option<usize>) {
        self.lines.resize(len, value);
    }

    fn len(&self) -> usize {
        self.lines.len()
    }

    // Preserve counted access when a lookup is replaced by a slice scan.
    fn as_slice(&self) -> &Self {
        self
    }

    fn get(&self, line: usize) -> Option<&Option<usize>> {
        self.probes.set(self.probes.get() + 1);
        self.lines.get(line)
    }

    fn iter(&self) -> impl DoubleEndedIterator<Item = &Option<usize>> + ExactSizeIterator {
        self.lines.iter().inspect(|_| {
            self.probes.set(self.probes.get() + 1);
        })
    }
}

#[cfg(test)]
impl std::ops::Index<usize> for CandidateIndex {
    type Output = Option<usize>;

    fn index(&self, line: usize) -> &Self::Output {
        self.probes.set(self.probes.get() + 1);
        &self.lines[line]
    }
}

#[cfg(test)]
impl std::ops::IndexMut<usize> for CandidateIndex {
    fn index_mut(&mut self, line: usize) -> &mut Self::Output {
        &mut self.lines[line]
    }
}

#[cfg(test)]
#[derive(Default)]
struct Rendering {
    text: String,
    line: usize,
    next_id: usize,
    // Keep the last outermost unbroken construct on each physical line.
    // Nested constructs become candidates only after their parent breaks.
    last_candidates: CandidateIndex,
    code_columns: std::collections::HashMap<usize, usize>,
}

#[cfg(test)]
impl Rendering {
    fn record_candidate(&mut self, id: usize) {
        self.last_candidates.resize(self.line + 1, None);
        self.last_candidates[self.line] = Some(id);
    }

    fn break_candidate(&self, width: usize) -> Option<usize> {
        self.text.split('\n').enumerate().find_map(|(line, text)| {
            if self
                .code_columns
                .get(&line)
                .copied()
                .unwrap_or_else(|| text.chars().count())
                <= width
            {
                return None;
            }
            self.last_candidates.get(line).copied().flatten()
        })
    }

    fn push(&mut self, text: &str) {
        record_render_work(text.chars().count());
        self.line += text.matches('\n').count();
        self.text.push_str(text);
    }

    fn current_indent(&self) -> usize {
        self.text
            .rsplit('\n')
            .next()
            .unwrap_or_default()
            .chars()
            .take_while(|c| *c == ' ')
            .count()
    }

    fn trailing_comment(&mut self, comment: &str) {
        self.record_code_columns();
        self.push(" ");
        self.push(comment);
    }

    fn record_code_columns(&mut self) {
        let columns = self
            .text
            .rsplit('\n')
            .next()
            .unwrap_or_default()
            .chars()
            .count();
        self.code_columns.entry(self.line).or_insert(columns);
    }

    /// Pushes text line by line; a line comment inside a line counts as a
    /// trailing comment for the line's code width.
    fn push_text(&mut self, text: &str) {
        let mut in_block = false;
        for (i, line) in text.split('\n').enumerate() {
            if i > 0 {
                self.push("\n");
            }
            match line_comment_start(line, &mut in_block) {
                Some(at) => {
                    let code = line[..at].trim_end();
                    self.push(code);
                    self.record_code_columns();
                    self.push(&line[code.len()..]);
                }
                None => self.push(line),
            }
        }
    }

    fn layout(&mut self, layout: &Layout, broken: &HashSet<usize>, inside_inline: bool) {
        match layout {
            Layout::Text(text) => self.push_text(text),
            Layout::TrailingComment(text) => self.trailing_comment(text),
            Layout::LineBreak => {
                let indent = self.current_indent();
                self.push("\n");
                self.push(&" ".repeat(indent));
            }
            Layout::Concat(parts) => {
                for part in parts {
                    self.layout(part, broken, inside_inline);
                }
            }
            Layout::Attributes {
                blocks,
                force_block,
            } => {
                let id = self.next_id;
                self.next_id += 1;
                if *force_block || broken.contains(&id) {
                    let indent = self.current_indent();
                    self.push("[");
                    for (index, block) in blocks.iter().enumerate() {
                        if index > 0 && block.gap_blank {
                            self.push("\n");
                        }
                        for (i, comment) in block.leading.iter().enumerate() {
                            if i > 0 && comment.blank_before {
                                self.push("\n");
                            }
                            self.push("\n");
                            self.push(&" ".repeat(indent + 2));
                            self.push(&comment.text);
                        }
                        if block.blank_before_node {
                            self.push("\n");
                        }
                        if let Some(item) = &block.layout {
                            self.push("\n");
                            self.push(&" ".repeat(indent + 2));
                            self.layout(item, broken, false);
                        }
                        for comment in &block.trailing {
                            self.trailing_comment(comment);
                        }
                    }
                    self.push("\n");
                    self.push(&" ".repeat(indent));
                    self.push("]");
                } else {
                    if !inside_inline && !blocks.is_empty() {
                        self.record_candidate(id);
                    }
                    self.push("[ ");
                    for (i, block) in blocks.iter().enumerate() {
                        if i > 0 {
                            self.push(", ");
                        }
                        if let Some(item) = &block.layout {
                            self.layout(item, broken, true);
                        }
                    }
                    self.push(" ]");
                }
            }
            Layout::Shapes(items) => {
                let id = self.next_id;
                self.next_id += 1;
                if broken.contains(&id) {
                    let indent = self.current_indent();
                    for (index, item) in items.iter().enumerate() {
                        self.push("\n");
                        self.push(&" ".repeat(indent + 2));
                        self.push(item);
                        if index + 1 < items.len() {
                            self.push(",");
                        }
                    }
                } else {
                    if !inside_inline && !items.is_empty() {
                        self.record_candidate(id);
                    }
                    self.push(" ");
                    self.push(&items.join(", "));
                }
            }
            Layout::Tuple(items) => {
                let id = self.next_id;
                self.next_id += 1;
                if broken.contains(&id) {
                    let indent = self.current_indent();
                    self.push("(");
                    for (i, item) in items.iter().enumerate() {
                        self.push("\n");
                        self.push(&" ".repeat(indent + 2));
                        self.layout(item, broken, false);
                        if i + 1 < items.len() {
                            self.push(",");
                        }
                    }
                    self.push("\n");
                    self.push(&" ".repeat(indent));
                    self.push(")");
                } else {
                    if !inside_inline && !items.is_empty() {
                        self.record_candidate(id);
                    }
                    self.push("(");
                    for (i, item) in items.iter().enumerate() {
                        if i > 0 {
                            self.push(", ");
                        }
                        self.layout(item, broken, true);
                    }
                    self.push(")");
                }
            }
        }
    }
}

#[cfg(test)]
thread_local! {
    static RENDER_WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
fn record_render_work(amount: usize) {
    RENDER_WORK.with(|work| work.set(work.get() + amount));
}

/// Start with the inline rendering. Break the last available construct on an
/// overlong line, render again, and stop when no overlong line can break.
/// Layout trailing comments are excluded by the recorded code-column count;
/// container trailing comments are attached after rendering.
#[cfg(test)]
fn render_layout_reference(layout: &Layout, indent: usize, options: &FormatOptions) -> Vec<String> {
    let mut broken = HashSet::new();
    loop {
        let mut rendered = Rendering::default();
        rendered.push(&indent_str(indent));
        rendered.layout(layout, &broken, false);
        let candidate = options
            .max_line_length
            .and_then(|width| rendered.break_candidate(width));
        match candidate {
            Some(id) => {
                broken.insert(id);
            }
            None => return rendered.text.split('\n').map(str::to_string).collect(),
        }
    }
}

fn render_layout(layout: &Layout, indent: usize, options: &FormatOptions) -> Vec<String> {
    let lines = rendering::render(layout, indent, options);
    #[cfg(test)]
    {
        // Keep oracle work out of the production measurement. Both renderers
        // use the same observer, so selecting the old renderer in production
        // still exposes its repeated whole-declaration work to the bound.
        let production_work = RENDER_WORK.with(std::cell::Cell::get);
        let expected = render_layout_reference(layout, indent, options);
        RENDER_WORK.with(|work| work.set(production_work));
        assert_eq!(
            lines, expected,
            "incremental rendering differs from the reference renderer"
        );
    }
    lines
}

/// Renders a field, tuple-field, or collection-element type, recursing through
/// tuples, arrays, maps, and optionals. Comments retain the whole type verbatim.
fn format_field_type(node: &SyntaxNode) -> Layout {
    if contains_comment(node) {
        return Layout::Text(node.text().to_string());
    }
    match node.kind() {
        SyntaxKind::PathType | SyntaxKind::StreamType => Layout::Text(tight_text(node)),
        SyntaxKind::PrimitiveType => {
            let mut out = primitive_keyword(node);
            if let Some(constraint) = child_node(node, SyntaxKind::Constraint) {
                out.push(' ');
                out.push_str(&format_constraint(&constraint));
            }
            Layout::Text(out)
        }
        SyntaxKind::OptionalType => {
            Layout::Concat(vec![field_type(node), Layout::Text("?".into())])
        }
        SyntaxKind::TupleType => Layout::Tuple(
            node.children()
                .filter(|c| c.kind() == SyntaxKind::TupleField)
                .map(|f| {
                    Layout::Concat(vec![
                        Layout::Text(format!("{}: ", child_tight(&f, SyntaxKind::Name))),
                        field_type(&f),
                    ])
                })
                .collect(),
        ),
        SyntaxKind::ArrayType => Layout::Concat(vec![
            Layout::Text("[".into()),
            field_type(node),
            Layout::Text(format!("; {}]", child_tight(node, SyntaxKind::Bound))),
        ]),
        SyntaxKind::MapType => {
            let mut types = node.children().filter(|c| is_field_type(c.kind()));
            let mut next = || {
                types
                    .next()
                    .map(|c| format_field_type(&c))
                    .unwrap_or_else(|| Layout::Text(String::new()))
            };
            Layout::Concat(vec![
                Layout::Text("[".into()),
                next(),
                Layout::Text(": ".into()),
                next(),
                Layout::Text(format!("; {}]", child_tight(node, SyntaxKind::Bound))),
            ])
        }
        _ => Layout::Text(tight_text(node)),
    }
}

// --- constraints ---------------------------------------------------------

/// Renders a `[ … ]` constraint: tight brackets, no spaces around `..`, single
/// spaces around `step` and `matches`. Scalar endpoints are direct `Literal`
/// children; a length bound is a `Bound` child. A constraint carrying a comment
/// is emitted verbatim so the comment survives (the never-drop-a-comment rule).
fn format_constraint(node: &SyntaxNode) -> String {
    if contains_comment(node) {
        return node.text().to_string();
    }
    let mut out = String::new();
    for element in node.children_with_tokens() {
        match element {
            NodeOrToken::Node(n) => out.push_str(&tight_text(&n)),
            NodeOrToken::Token(t) => match t.kind() {
                SyntaxKind::LBracket => out.push('['),
                SyntaxKind::RBracket => out.push(']'),
                SyntaxKind::DotDot => out.push_str(".."),
                SyntaxKind::StepKw => push_keyword(&mut out, "step"),
                SyntaxKind::MatchesKw => push_keyword(&mut out, "matches"),
                _ => {}
            },
        }
    }
    out
}

/// Appends a constraint keyword with a leading space, unless it opens the
/// constraint (a bare `[matches P]`), then a trailing space for its operand.
fn push_keyword(out: &mut String, keyword: &str) {
    if !out.ends_with('[') {
        out.push(' ');
    }
    out.push_str(keyword);
    out.push(' ');
}

// --- token helpers -------------------------------------------------------

/// The two-space indentation for `level`.
fn indent_str(level: usize) -> String {
    "  ".repeat(level)
}

/// The number of line breaks in source `text`: each LF, and each CR that is
/// not followed by an LF. A CRLF pair is one line break.
fn line_breaks(text: &str) -> usize {
    let bytes = text.as_bytes();
    (0..bytes.len())
        .filter(|&at| match bytes[at] {
            b'\n' => true,
            b'\r' => bytes.get(at + 1) != Some(&b'\n'),
            _ => false,
        })
        .count()
}

/// Whether a comment token spans a line break. A line comment ends before its
/// LF, so the CR of a CRLF pair is the last character of its text; that CR
/// belongs to the break that follows the token, not to the comment.
fn comment_breaks_line(text: &str) -> bool {
    line_breaks(text.strip_suffix('\r').unwrap_or(text)) > 0
}

fn is_comment(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::LineComment | SyntaxKind::BlockComment | SyntaxKind::DocComment
    )
}

/// Documentation comments share a token kind for line and block forms.
fn is_line_comment(token: &ridl_syntax::SyntaxToken) -> bool {
    is_comment(token.kind()) && token.text().starts_with("//")
}

/// The prefix of `internal` / `error` / `open` modifiers, in source order, each with a
/// trailing space. Modifiers are surface, not wire identity, so source order is
/// preserved rather than normalised.
fn modifiers_prefix(node: &SyntaxNode) -> String {
    let mut out = String::new();
    for element in node.children_with_tokens() {
        if let NodeOrToken::Token(t) = element {
            match t.kind() {
                SyntaxKind::InternalKw | SyntaxKind::ErrorKw | SyntaxKind::OpenKw => {
                    out.push_str(t.text());
                    out.push(' ');
                }
                _ => {}
            }
        }
    }
    out
}

/// The primitive keyword token text of a `PrimitiveType`.
fn primitive_keyword(node: &SyntaxNode) -> String {
    node.children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| {
            matches!(
                t.kind(),
                SyntaxKind::BooleanKw
                    | SyntaxKind::IntegerKw
                    | SyntaxKind::FloatKw
                    | SyntaxKind::StringKw
                    | SyntaxKind::BytesKw
            )
        })
        .map(|t| t.text().to_string())
        .unwrap_or_default()
}

/// The first child node of `kind`.
fn child_node(node: &SyntaxNode, kind: SyntaxKind) -> Option<SyntaxNode> {
    node.children().find(|c| c.kind() == kind)
}

/// Whether `node` has a direct child token of `kind`.
fn has_token(node: &SyntaxNode, kind: SyntaxKind) -> bool {
    node.children_with_tokens()
        .any(|e| matches!(e, NodeOrToken::Token(t) if t.kind() == kind))
}

/// The first child node of `kind`, rendered as its tight token concatenation,
/// or the empty string when absent.
fn child_tight(node: &SyntaxNode, kind: SyntaxKind) -> String {
    child_node(node, kind)
        .map(|n| tight_text(&n))
        .unwrap_or_default()
}

/// Concatenates every non-trivia token under `node`, with no separators — the
/// canonical rendering of an atom (qualified name, unit expression, literal,
/// length bound) whose parts never take internal spacing. An atom carrying a
/// comment is emitted verbatim so the comment survives.
fn tight_text(node: &SyntaxNode) -> String {
    if contains_comment(node) {
        return node.text().to_string();
    }
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
        .map(|t| t.text().to_string())
        .collect()
}

/// Whether any token anywhere under `node` is a comment.
fn contains_comment(node: &SyntaxNode) -> bool {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .any(|t| is_comment(t.kind()))
}

/// Whether any direct child token of `node` is a comment — a comment wedged
/// among the node's own tokens, which token-stitching synthesis would drop.
fn has_direct_comment(node: &SyntaxNode) -> bool {
    node.children_with_tokens()
        .any(|e| matches!(e, NodeOrToken::Token(t) if is_comment(t.kind())))
}

/// Whether a comment is a direct child of the init of a `type` or of a struct
/// field. Such a comment is a child of the `InitValue` node, not of the
/// declaration, and the token stitching of those two declarations writes the
/// literal only.
fn has_comment_in_type_or_field_init(node: &SyntaxNode) -> bool {
    matches!(node.kind(), SyntaxKind::TypeDef | SyntaxKind::FieldDef)
        && child_node(node, SyntaxKind::InitValue).is_some_and(|init| has_direct_comment(&init))
}

/// Whether direct comments need the single-line fallback. Brace definitions
/// (including standalone enumsets and inline services) and attribute blocks
/// handle direct comments in their own renderers.
fn is_single_line_element(node: &SyntaxNode) -> bool {
    match node.kind() {
        SyntaxKind::StructDef
        | SyntaxKind::EnumDef
        | SyntaxKind::UnionDef
        | SyntaxKind::InterfaceDef
        | SyntaxKind::SystemDef
        | SyntaxKind::ComponentDef
        | SyntaxKind::DistributionDef
        | SyntaxKind::DeploymentDef
        | SyntaxKind::MachineDef
        | SyntaxKind::AttrBlock => false,
        SyntaxKind::EnumSetDef | SyntaxKind::ServiceDef => !has_token(node, SyntaxKind::LBrace),
        _ => true,
    }
}

#[cfg(test)]
#[path = "../tests/support/invariants.rs"]
mod test_invariants;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rsdl_container_bodies_use_one_member_per_line() {
        for width in [100, 60, 40] {
            for (source, expected) in [
                (
                    "system Vehicle { Cruise, Lane, Panel, Backend, veh.diag.Access }",
                    "system Vehicle {\n  Cruise\n  Lane\n  Panel\n  Backend\n  veh.diag.Access\n}",
                ),
                (
                    "distribution Adas [tier=PLATFORM] { Cruise, Lane, veh.diag.Access, }",
                    "distribution Adas [ tier = PLATFORM ] {\n  Cruise\n  Lane\n  veh.diag.Access\n}",
                ),
                (
                    "component Panel { requires  CruiseControl, requires LaneAssist, }",
                    "component Panel {\n  requires CruiseControl\n  requires LaneAssist\n}",
                ),
                (
                    "component Solo [instances=solo] {}",
                    "component Solo [ instances = solo ] {}",
                ),
                ("system Empty {}", "system Empty {}"),
                ("distribution Empty {}", "distribution Empty {}"),
                (
                    "system S { veh . topology . Cruise . primary [linux.cpuset=(2)] }",
                    "system S {\n  veh.topology.Cruise.primary [\n    linux.cpuset = (2)\n  ]\n}",
                ),
            ] {
                // The dotted member's attribute block fits at the wider widths.
                let expected = if source.starts_with("system S") && width > 40 {
                    "system S {\n  veh.topology.Cruise.primary [ linux.cpuset = (2) ]\n}"
                } else {
                    expected
                };
                assert_profile_format(
                    &format!("package p\n{source}\n"),
                    &format!("package p\n\n{expected}\n"),
                    Profile::Rsdl,
                    &FormatOptions {
                        max_line_length: Some(width),
                    },
                );
            }
        }
    }

    /// A lone CR is one line break, as an LF is, and a CRLF pair is one line
    /// break: a file with either line ending formats to the same text as the
    /// same file with LF line endings. Output the formatter lays out itself
    /// uses LF; a member kept verbatim keeps the line endings it had.
    #[test]
    fn a_lone_cr_and_a_crlf_pair_each_format_as_one_line_break() {
        let lf = "// Copyright Acme\n\npackage p\n\n\n// lead\nstruct S { // brace\n  a : A   // note\n  // own line\n  b : B\n\n\n  c : C\n}\n/// doc\nstruct T {\n  a : A\n}\nstruct U {\n  // first\n  a : A\n}\nstruct V {\n  a : A\n  b : B\n}\n";
        let expected = format(lf, Profile::Typl, &FormatOptions::default());
        let FormatOutcome::Formatted(text) = &expected else {
            panic!("the LF source must format: {expected:?}");
        };
        assert!(text.contains("  a: A // note\n  // own line\n  b: B\n\n  c: C\n"));
        assert!(text.contains("struct U {\n  // first\n  a: A\n}\n"));
        assert!(text.contains("struct V {\n  a: A\n  b: B\n}\n"));
        for ending in ["\r", "\r\n"] {
            let source = lf.replace('\n', ending);
            assert_eq!(
                format(&source, Profile::Typl, &FormatOptions::default()),
                expected,
                "line ending {ending:?}",
            );
        }
    }

    /// The CR that ends a line comment's text belongs to the break after the
    /// token; a CR or an LF inside a block comment is a break of its own.
    #[test]
    fn a_comment_breaks_a_line_only_inside_its_own_text() {
        assert!(!comment_breaks_line("/// x\r"));
        assert!(!comment_breaks_line("// x"));
        assert!(comment_breaks_line("/* a\rb */"));
        assert!(comment_breaks_line("/* a\nb */"));
        assert!(comment_breaks_line("/* a\r\nb */"));
    }

    /// A member with an inline annotation comment formats the same with an LF,
    /// a lone CR or a CRLF pair as its line ending. The CR of a CRLF pair is
    /// the last character of a line comment's text and is not a line break of
    /// its own.
    #[test]
    fn an_inline_annotation_comment_formats_the_same_with_any_line_ending() {
        let lf = "package p\ninterface I {\n  query  q():T [persist] // a\n  @ 10ms\n}\n";
        let expected = format(lf, Profile::Ridl, &FormatOptions::default());
        assert_eq!(
            expected,
            FormatOutcome::Formatted(
                "package p\n\ninterface I {\n  query q(): T @10ms [ persist ] // a\n}\n"
                    .to_string()
            )
        );
        for ending in ["\r", "\r\n"] {
            assert_eq!(
                format(
                    &lf.replace('\n', ending),
                    Profile::Ridl,
                    &FormatOptions::default()
                ),
                expected,
                "line ending {ending:?}",
            );
        }
    }

    /// A comment on its own line between a member's annotations, or a block
    /// comment that spans lines there, sends the member down the verbatim
    /// path when the line break is a lone CR, as it does for an LF. The
    /// verbatim member keeps its source line breaks.
    #[test]
    fn a_lone_cr_before_an_annotation_comment_keeps_the_member_verbatim() {
        for (member, ending) in [
            "query  q():T [persist] // a\n  // b\n  @ 10ms",
            "query  q():T [persist] /* a\nb */ @ 10ms",
        ]
        .into_iter()
        .flat_map(|member| ["\n", "\r", "\r\n"].map(|ending| (member, ending)))
        {
            let member = member.replace('\n', ending);
            assert_eq!(
                format(
                    &format!("package p\ninterface I {{\n  {member}\n}}\n"),
                    Profile::Ridl,
                    &FormatOptions::default(),
                ),
                FormatOutcome::Formatted(format!("package p\n\ninterface I {{\n  {member}\n}}\n")),
                "line ending {ending:?}",
            );
        }
    }

    #[test]
    fn a_leading_comment_block_is_kept() {
        let block = "// Copyright Acme\n//\n// SPDX-License-Identifier: MIT\n";
        for profile in [Profile::Typl, Profile::Ridl, Profile::Rsdl] {
            for separator in ["\n", ""] {
                let source = format!("{block}{separator}package p\n");
                assert_profile_format(&source, &source, profile, &FormatOptions::default());
            }
        }
    }

    #[test]
    fn rsdl_component_header_width_counts_the_opening_brace() {
        let source = "package p\ncomponent Cruise [instances=(primary,backup,),deprecated=\"use Cruise2\",rust.crate=\"cruise\",someip.serviceId=4660,linux.realtime,] { offers veh.adas.AdaptiveCruise }\n";
        let block = "package p\n\ncomponent Cruise [\n  instances = (primary, backup)\n  deprecated = \"use Cruise2\"\n  rust.crate = \"cruise\"\n  someip.serviceId = 4660\n  linux.realtime\n] {\n  offers veh.adas.AdaptiveCruise\n}\n";
        let inline = "package p\n\ncomponent Cruise [ instances = (primary, backup), deprecated = \"use Cruise2\", rust.crate = \"cruise\", someip.serviceId = 4660, linux.realtime ] {\n  offers veh.adas.AdaptiveCruise\n}\n";
        for (width, expected) in [(143, block), (144, inline)] {
            assert_profile_format(
                source,
                expected,
                Profile::Rsdl,
                &FormatOptions {
                    max_line_length: Some(width),
                },
            );
        }
        let empty_source = source.replace("{ offers veh.adas.AdaptiveCruise }", "{}");
        for (width, expected) in [
            (
                144,
                block.replace("{\n  offers veh.adas.AdaptiveCruise\n}", "{}"),
            ),
            (
                145,
                inline.replace("{\n  offers veh.adas.AdaptiveCruise\n}", "{}"),
            ),
        ] {
            assert_profile_format(
                &empty_source,
                &expected,
                Profile::Rsdl,
                &FormatOptions {
                    max_line_length: Some(width),
                },
            );
        }
    }

    #[test]
    fn rsdl_container_comments_keep_their_positions() {
        for (source, expected) in [
            (
                "component  Cruise { // brace\n offers   veh.adas.AdaptiveCruise\n // next\n requires LaneAssist\n}",
                "component Cruise { // brace\n  offers veh.adas.AdaptiveCruise\n  // next\n  requires LaneAssist\n}",
            ),
            (
                "component  Cruise /* header */ [ external ] { requires LaneAssist }",
                "component  Cruise /* header */ [ external ] {\n  requires LaneAssist\n}",
            ),
            (
                "component  Cruise // header\n{ offers veh.adas.AdaptiveCruise }",
                "component  Cruise // header\n{\n  offers veh.adas.AdaptiveCruise\n}",
            ),
            (
                "component Cruise [instances= /* value */ (primary,backup)] { requires LaneAssist }",
                "component Cruise [instances= /* value */ (primary,backup)] {\n  requires LaneAssist\n}",
            ),
            (
                "component C { offers a /* ref */ .B [external] }",
                "component C {\n  offers a /* ref */ .B [ external ]\n}",
            ),
            (
                "system S { Cruise /* line */ [external] }",
                "system S {\n  Cruise /* line */ [external]\n}",
            ),
        ] {
            for width in [100, 60, 40] {
                assert_profile_format(
                    &format!("package p\n{source}\n"),
                    &format!("package p\n\n{expected}\n"),
                    Profile::Rsdl,
                    &FormatOptions {
                        max_line_length: Some(width),
                    },
                );
            }
        }
        let comment = "x".repeat(120);
        for width in [100, 60, 40] {
            assert_profile_format(
                &format!("package p\ncomponent C [external] {{ // {comment}\n requires A\n}}\n"),
                &format!(
                    "package p\n\ncomponent C [ external ] {{ // {comment}\n  requires A\n}}\n"
                ),
                Profile::Rsdl,
                &FormatOptions {
                    max_line_length: Some(width),
                },
            );
        }
    }

    #[test]
    fn rsdl_machine_body_reuses_shared_member_lines() {
        let source = "package p\ndeployment Bench for S { machine DevBox { Cruise.primary, Panel [linux.cpuset=(2,3)], } }\n";
        let parsed = ridl_syntax::parse(source, Profile::Rsdl);
        assert!(parsed.errors().is_empty());
        let machine = parsed
            .syntax()
            .descendants()
            .find(|node| node.kind() == SyntaxKind::MachineDef)
            .unwrap();
        for width in [100, 60, 40] {
            let options = FormatOptions {
                max_line_length: Some(width),
            };
            let expected = vec![
                "  machine DevBox {",
                "    Cruise.primary",
                "    Panel [ linux.cpuset = (2, 3) ]",
                "  }",
            ];
            let actual = format_block_def(&machine, 1, "machine", &options);
            assert_eq!(actual, expected);
            let output = format!(
                "package p\ndeployment Bench for S {{\n{}\n}}\n",
                actual.join("\n")
            );
            assert_eq!(
                test_invariants::syntax_structure(source, Profile::Rsdl),
                test_invariants::syntax_structure(&output, Profile::Rsdl)
            );
            assert_eq!(
                test_invariants::content_tokens(source, Profile::Rsdl),
                test_invariants::content_tokens(&output, Profile::Rsdl)
            );
            let parsed = ridl_syntax::parse(&output, Profile::Rsdl);
            assert!(parsed.errors().is_empty());
            let machine = parsed
                .syntax()
                .descendants()
                .find(|node| node.kind() == SyntaxKind::MachineDef)
                .unwrap();
            assert_eq!(format_block_def(&machine, 1, "machine", &options), actual);
        }
    }

    #[test]
    fn rsdl_broken_system_is_left_unformatted() {
        let source = "package p\nsystem Broken { Cruise\n";
        assert!(matches!(
            format(source, Profile::Rsdl, &FormatOptions::default()),
            FormatOutcome::ParseErrors(_)
        ));
    }

    #[test]
    fn rsdl_container_goldens_keep_structure_and_comments() {
        for (source, expected) in [
            (
                include_str!("../test_data/input/component.rsdl"),
                include_str!("../test_data/formatted/component.rsdl"),
            ),
            (
                include_str!("../test_data/input/rsdl_attribute_positions.rsdl"),
                include_str!("../test_data/formatted/rsdl_attribute_positions.rsdl"),
            ),
            (
                include_str!("../test_data/input/deployment.rsdl"),
                include_str!("../test_data/formatted/deployment.rsdl"),
            ),
        ] {
            assert_profile_format(source, expected, Profile::Rsdl, &FormatOptions::default());
        }
    }

    #[test]
    fn rsdl_deployment_places_nested_machine_members_on_separate_lines() {
        let source = "package p\ndeployment Production for Vehicle {\n machine AdasHpc [labels=(ASIL_B)] {Cruise.primary, Lane, veh.diag.Access}\n machine Cockpit {Cruise.backup, Panel [linux.cpuset=(2,3)]}\n machine Cloud [external] { Backend }\n}\n";
        let expected = "package p\n\ndeployment Production for Vehicle {\n  machine AdasHpc [ labels = (ASIL_B) ] {\n    Cruise.primary\n    Lane\n    veh.diag.Access\n  }\n  machine Cockpit {\n    Cruise.backup\n    Panel [ linux.cpuset = (2, 3) ]\n  }\n  machine Cloud [ external ] {\n    Backend\n  }\n}\n";
        for width in [100, 60, 40] {
            let expected = if width == 40 {
                expected.replace(
                    "  machine AdasHpc [ labels = (ASIL_B) ] {",
                    "  machine AdasHpc [\n    labels = (ASIL_B)\n  ] {",
                )
            } else {
                expected.to_string()
            };
            assert_profile_format(
                source,
                &expected,
                Profile::Rsdl,
                &FormatOptions {
                    max_line_length: Some(width),
                },
            );
        }
    }

    #[test]
    fn rsdl_deployment_header_keeps_for_before_breakable_attributes() {
        let source = "package p\ndeployment  Bench for veh .topology .Vehicle [labels=(QM)] {machine DevBox {}}\n";
        let inline = "package p\n\ndeployment Bench for veh.topology.Vehicle [ labels = (QM) ] {\n  machine DevBox {}\n}\n";
        let block = "package p\n\ndeployment Bench for veh.topology.Vehicle [\n  labels = (QM)\n] {\n  machine DevBox {}\n}\n";
        for (width, expected) in [(100, inline), (61, inline), (60, block), (40, block)] {
            assert_profile_format(
                source,
                expected,
                Profile::Rsdl,
                &FormatOptions {
                    max_line_length: Some(width),
                },
            );
        }
        assert_profile_format(
            "package p\ndeployment  Empty for veh .topology .Vehicle {}\n",
            "package p\n\ndeployment Empty for veh.topology.Vehicle {}\n",
            Profile::Rsdl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn rsdl_machine_gaps_and_between_machine_comments_follow_source() {
        for (source, expected) in [
            (
                "machine  A {}, machine  B {}",
                "  machine A {}\n  machine B {}",
            ),
            (
                "machine  A {}\n\nmachine  B {}",
                "  machine A {}\n\n  machine B {}",
            ),
            (
                "machine  A {}\n// second\nmachine  B {}",
                "  machine A {}\n  // second\n  machine B {}",
            ),
            (
                "machine  A {}\n\n/// second\n\nmachine  B {}",
                "  machine A {}\n\n  /// second\n\n  machine B {}",
            ),
        ] {
            for width in [100, 60, 40] {
                assert_profile_format(
                    &format!("package p\ndeployment  D for S {{\n{source}\n}}\n"),
                    &format!("package p\n\ndeployment D for S {{\n{expected}\n}}\n"),
                    Profile::Rsdl,
                    &FormatOptions {
                        max_line_length: Some(width),
                    },
                );
            }
        }
    }

    #[test]
    fn rsdl_comments_after_machine_separators_stay_between_members() {
        for comment in ["/* note */", "// note\n", "/// note\n"] {
            let source = format!(
                "package p\ndeployment D for S {{ machine A {{}}, {comment} machine B {{}} }}\n"
            );
            let expected = format!(
                "package p\n\ndeployment D for S {{\n  machine A {{}}\n  {}\n  machine B {{}}\n}}\n",
                comment.trim_end()
            );
            for width in [100, 60, 40] {
                assert_profile_format(
                    &source,
                    &expected,
                    Profile::Rsdl,
                    &FormatOptions {
                        max_line_length: Some(width),
                    },
                );
            }
        }
    }

    #[test]
    fn rsdl_machine_gap_comments_ignore_optional_commas() {
        for (first, second) in [("", ""), ("First", "Second")] {
            let body = |name: &str, member: &str| {
                if member.is_empty() {
                    format!("  machine {name} {{}}")
                } else {
                    format!("  machine {name} {{\n    {member}\n  }}")
                }
            };
            for (comment, rendered) in [
                ("/* note */", "/* note */"),
                ("// note\n", "// note"),
                ("/// note\n", "/// note"),
                ("/* first */ /* second */", "/* first */\n  /* second */"),
                ("// first\n// second\n", "// first\n  // second"),
                ("/// first\n/// second\n", "/// first\n  /// second"),
                ("/* first */ // second\n", "/* first */\n  // second"),
            ] {
                for separator in ["", ","] {
                    let source = format!(
                        "package p\ndeployment D for S {{ machine A {{ {first} }}{separator} {comment} machine B {{ {second} }} }}\n"
                    );
                    let expected = format!(
                        "package p\n\ndeployment D for S {{\n{}\n  {}\n{}\n}}\n",
                        body("A", first),
                        rendered,
                        body("B", second)
                    );
                    let tail_source = format!(
                        "package p\ndeployment D for S {{ machine A {{ {first} }}{separator} {comment} }}\n"
                    );
                    let tail_expected = format!(
                        "package p\n\ndeployment D for S {{\n{}\n  {}\n}}\n",
                        body("A", first),
                        rendered
                    );
                    for width in [100, 60, 40] {
                        let options = FormatOptions {
                            max_line_length: Some(width),
                        };
                        assert_profile_format(&source, &expected, Profile::Rsdl, &options);
                        assert_profile_format(
                            &tail_source,
                            &tail_expected,
                            Profile::Rsdl,
                            &options,
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn rsdl_bare_dotted_reference_comments_survive_layout() {
        for (source, expected) in [
            (
                "system S { a /* reference */ .b [external] }",
                "system S {\n  a /* reference */ .b [ external ]\n}",
            ),
            (
                "distribution D { a /* reference */ .b [external] }",
                "distribution D {\n  a /* reference */ .b [ external ]\n}",
            ),
            (
                "deployment D for S { machine A { a /* reference */ .b [external] } }",
                "deployment D for S {\n  machine A {\n    a /* reference */ .b [ external ]\n  }\n}",
            ),
        ] {
            for width in [100, 60, 40] {
                assert_profile_format(
                    &format!("package p\n{source}\n"),
                    &format!("package p\n\n{expected}\n"),
                    Profile::Rsdl,
                    &FormatOptions {
                        max_line_length: Some(width),
                    },
                );
            }
        }
    }

    #[test]
    fn rsdl_nested_member_width_counts_machine_indentation() {
        let source = "package p\ndeployment Bench for S { machine DevBox { LongerPanel [linux.cpuset=(2,3)] } }\n";
        let inline = "package p\n\ndeployment Bench for S {\n  machine DevBox {\n    LongerPanel [ linux.cpuset = (2, 3) ]\n  }\n}\n";
        let block = "package p\n\ndeployment Bench for S {\n  machine DevBox {\n    LongerPanel [\n      linux.cpuset = (2, 3)\n    ]\n  }\n}\n";
        assert_eq!(
            "    LongerPanel [ linux.cpuset = (2, 3) ]".chars().count(),
            41
        );
        for width in [39, 40, 41] {
            assert_profile_format(
                source,
                if width < 41 { block } else { inline },
                Profile::Rsdl,
                &FormatOptions {
                    max_line_length: Some(width),
                },
            );
        }
    }

    #[test]
    fn review_populated_machine_separator_comments_stay_between_members() {
        for comment in ["/* note */", "// note\n", "/// note\n"] {
            let source = format!(
                "package p\ndeployment D for S {{ machine A {{ First }}, {comment} machine B {{ Second }} }}\n"
            );
            let expected = format!(
                "package p\n\ndeployment D for S {{\n  machine A {{\n    First\n  }}\n  {}\n  machine B {{\n    Second\n  }}\n}}\n",
                comment.trim_end()
            );
            for width in [100, 60, 40] {
                assert_profile_format(
                    &source,
                    &expected,
                    Profile::Rsdl,
                    &FormatOptions {
                        max_line_length: Some(width),
                    },
                );
            }
        }
    }

    #[test]
    fn review_rsdl_sibling_headers_and_component_lines_read_width() {
        for keyword in ["system", "distribution"] {
            let source = format!("package p\n{keyword} S [labels=(QM)] {{ C }}\n");
            let header = format!("{keyword} S [ labels = (QM) ] {{");
            let boundary = header.chars().count();
            let inline = format!("package p\n\n{header}\n  C\n}}\n");
            let broken = format!("package p\n\n{keyword} S [\n  labels = (QM)\n] {{\n  C\n}}\n");
            for (width, expected) in [(100, &inline), (boundary, &inline), (boundary - 1, &broken)]
            {
                assert_profile_format(
                    &source,
                    expected,
                    Profile::Rsdl,
                    &FormatOptions {
                        max_line_length: Some(width),
                    },
                );
            }
        }
        for keyword in ["offers", "requires"] {
            let source =
                format!("package p\ncomponent C {{ {keyword} pkg .long .Member [external] }}\n");
            let line = format!("  {keyword} pkg.long.Member [ external ]");
            let boundary = line.chars().count();
            let inline = format!("package p\n\ncomponent C {{\n{line}\n}}\n");
            let broken = format!(
                "package p\n\ncomponent C {{\n  {keyword} pkg.long.Member [\n    external\n  ]\n}}\n"
            );
            for (width, expected) in [(100, &inline), (boundary, &inline), (boundary - 1, &broken)]
            {
                assert_profile_format(
                    &source,
                    expected,
                    Profile::Rsdl,
                    &FormatOptions {
                        max_line_length: Some(width),
                    },
                );
            }
        }
    }

    #[test]
    fn review_distribution_body_comments_do_not_bypass_layout() {
        let source = "package p\ndistribution  D { C .primary,\n// second\n C .backup }\n";
        let expected = "package p\n\ndistribution D {\n  C.primary\n  // second\n  C.backup\n}\n";
        for width in [100, 60, 40] {
            assert_profile_format(
                source,
                expected,
                Profile::Rsdl,
                &FormatOptions {
                    max_line_length: Some(width),
                },
            );
        }
    }

    #[test]
    fn rsdl_nested_machine_body_formats_comments_and_preserves_gaps() {
        let source = "package p\ndeployment D for S {machine  M { // brace\n C [external]\n // next\n D [labels=(QM)]\n\n // leading\n E [linux.cpuset=(2,3)] // member\n}}\n";
        let expected = "package p\n\ndeployment D for S {\n  machine M { // brace\n    C [ external ]\n    // next\n    D [ labels = (QM) ]\n\n    // leading\n    E [ linux.cpuset = (2, 3) ] // member\n  }\n}\n";
        for width in [100, 60, 40] {
            assert_profile_format(
                source,
                expected,
                Profile::Rsdl,
                &FormatOptions {
                    max_line_length: Some(width),
                },
            );
        }
    }

    #[test]
    fn rsdl_deployment_and_machine_header_comments_keep_their_scope() {
        for (source, expected) in [
            (
                "deployment  D for /* clause */ S [labels=(QM)] { machine  M { C } }",
                "deployment  D for /* clause */ S [labels=(QM)] {\n  machine M {\n    C\n  }\n}",
            ),
            (
                "deployment  D for S // header\n{ machine  M { C } }",
                "deployment  D for S // header\n{\n  machine M {\n    C\n  }\n}",
            ),
            (
                "deployment D for S { machine  M /* header */ [external] { C } }",
                "deployment D for S {\n  machine  M /* header */ [external] {\n    C\n  }\n}",
            ),
            (
                "deployment D for S { machine  M // header\n { C } }",
                "deployment D for S {\n  machine  M // header\n  {\n    C\n  }\n}",
            ),
            (
                "deployment  D for a /* ref */ .S [labels=(QM)] { machine M {} }",
                "deployment D for a /* ref */ .S [ labels = (QM) ] {\n  machine M {}\n}",
            ),
        ] {
            for width in [100, 60, 40] {
                let expected = if source.contains("a /* ref */ .S") && width == 40 {
                    "deployment D for a /* ref */ .S [\n  labels = (QM)\n] {\n  machine M {}\n}"
                } else {
                    expected
                };
                assert_profile_format(
                    &format!("package p\n{source}\n"),
                    &format!("package p\n\n{expected}\n"),
                    Profile::Rsdl,
                    &FormatOptions {
                        max_line_length: Some(width),
                    },
                );
            }
        }
    }

    #[test]
    fn all_seven_declaration_kinds_have_canonical_dispatch() {
        for width in [100, 60, 40] {
            assert_profile_format(
                "package p\ncomponent  C {}\nsystem  S { C }\ndistribution  Dist { C }\ndeployment  D for S { machine  M { C } }\n",
                "package p\n\ncomponent C {}\n\nsystem S {\n  C\n}\n\ndistribution Dist {\n  C\n}\n\ndeployment D for S {\n  machine M {\n    C\n  }\n}\n",
                Profile::Rsdl,
                &FormatOptions {
                    max_line_length: Some(width),
                },
            );
            assert_profile_format(
                "package p\ninterface  I {signal  s:T}\nservice  Named : I,\nservice  Inline {signal  s:T}\n",
                "package p\n\ninterface I {\n  signal s: T\n}\n\nservice Named: I\n\nservice Inline {\n  signal s: T\n}\n",
                Profile::Ridl,
                &FormatOptions {
                    max_line_length: Some(width),
                },
            );
        }
    }

    #[test]
    fn rsdl_broken_deployment_is_left_unformatted() {
        assert!(matches!(
            format(
                "package p\ndeployment Broken {}\n",
                Profile::Rsdl,
                &FormatOptions::default()
            ),
            FormatOutcome::ParseErrors(_)
        ));
    }

    #[test]
    fn default_options_use_a_hundred_column_limit() {
        assert_eq!(FormatOptions::default().max_line_length, Some(100));
    }

    fn formatted(input: &str) -> String {
        match format(input, Profile::Typl, &FormatOptions::default()) {
            FormatOutcome::Formatted(s) => s,
            FormatOutcome::ParseErrors(errors) => {
                panic!("expected a formatted result, got parse errors: {errors:?}")
            }
        }
    }

    #[test]
    fn a_leading_byte_order_mark_is_removed() {
        for (input, expected) in [
            ("\u{feff}package p\n", "package p\n"),
            (
                "\u{feff}// a comment\npackage p\n",
                "// a comment\npackage p\n",
            ),
            ("\u{feff}/// A doc.\npackage p\n", "/// A doc.\npackage p\n"),
            (
                "\u{feff}// lint: allow missing-docs -- r\npackage p\n",
                "// lint: allow missing-docs -- r\npackage p\n",
            ),
        ] {
            let output = formatted(input);
            assert_eq!(output, expected, "{input:?}");
            assert_eq!(formatted(&output), output, "{input:?}");
        }
    }

    #[test]
    fn several_match_clauses_are_spaced_and_idempotent() {
        let input = "package p\ntype T:string[1..8 matches /a/ matches /b/]\n";
        let expected = "package p\n\ntype T: string [1..8 matches /a/ matches /b/]\n";
        let output = formatted(input);
        assert_eq!(output, expected);
        assert_eq!(formatted(&output), output);
    }

    /// `match` in a constraint becomes `matches` everywhere, a constraint and
    /// a declaration kept verbatim because of a comment included; the same
    /// letters in a comment, a string or a regex do not change.
    #[test]
    fn the_old_match_keyword_becomes_matches() {
        for (profile, input, expected) in [
            (
                Profile::Typl,
                "package p\ntype T:string[1..8 match /a/ match P]\n",
                "package p\n\ntype T: string [1..8 matches /a/ matches P]\n",
            ),
            (
                Profile::Typl,
                "package p\ntype T: string [match /match a/]\n",
                "package p\n\ntype T: string [matches /match a/]\n",
            ),
            (
                Profile::Typl,
                "package p\n\ntype T: string [1..8 /* match */ match /a/]\n",
                "package p\n\ntype T: string [1..8 /* match */ matches /a/]\n",
            ),
            (
                Profile::Typl,
                "package p\n\ntype T: /* match */ string [1..8 match /a/] = \"match\"\n",
                "package p\n\ntype T: /* match */ string [1..8 matches /a/] = \"match\"\n",
            ),
            (
                Profile::Ridl,
                "package p\n\n/// A match /a/.\nstruct S {\n  t: string [3..3 match /a/] // match /a/\n}\n",
                "package p\n\n/// A match /a/.\nstruct S {\n  t: string [3..3 matches /a/] // match /a/\n}\n",
            ),
            (
                Profile::Ridl,
                "package p\ninterface I{\n    signal   s:string[1..8 match /a/]@10ms\n}\n",
                "package p\n\ninterface I {\n  signal s: string [1..8 matches /a/] @10ms\n}\n",
            ),
        ] {
            let FormatOutcome::Formatted(output) =
                format(input, profile, &FormatOptions::default())
            else {
                panic!("{input:?} has parse errors");
            };
            assert_eq!(output, expected, "{input:?}");
            assert_eq!(
                format(&output, profile, &FormatOptions::default()),
                FormatOutcome::Formatted(output.clone()),
                "{input:?}"
            );
        }
    }

    #[test]
    fn broken_input_returns_parse_errors_untouched() {
        // A missing `package` is FORM-104; a broken file is never rewritten.
        let outcome = format("type 123 :: [\n", Profile::Typl, &FormatOptions::default());
        let FormatOutcome::ParseErrors(errors) = outcome else {
            panic!("expected parse errors for broken input");
        };
        assert!(!errors.is_empty());
        for (input, profile) in [
            ("package p\ninterface Broken {\n", Profile::Ridl),
            (
                "package p\ncomponent Broken { requires A B }\n",
                Profile::Rsdl,
            ),
        ] {
            assert!(matches!(
                format(input, profile, &FormatOptions::default()),
                FormatOutcome::ParseErrors(_)
            ));
        }
    }

    #[test]
    fn missing_package_is_a_parse_error_not_a_format() {
        assert!(matches!(
            format(
                "type Speed: km/h\n",
                Profile::Typl,
                &FormatOptions::default()
            ),
            FormatOutcome::ParseErrors(_)
        ));
    }

    #[test]
    fn tight_colon_replaces_alignment() {
        let input = "package p\ntype Speed       : km/h [0.0..250.0 step 0.5] = 0.0\n";
        assert_eq!(
            formatted(input),
            "package p\n\ntype Speed: km/h [0.0..250.0 step 0.5] = 0.0\n",
        );
    }

    #[test]
    fn separator_commas_become_one_member_per_line() {
        let input = "package p\nenum Warning { LOW_FUEL = 0, CHECK_ENGINE = 1, }\n";
        assert_eq!(
            formatted(input),
            "package p\n\nenum Warning {\n  LOW_FUEL = 0\n  CHECK_ENGINE = 1\n}\n",
        );
    }

    /// A comment after a separator comma that is on a line of its own leads the
    /// next member, on its own line; a comment after a comma on the member's
    /// line stays trailing.
    #[test]
    fn a_comment_after_a_comma_on_its_own_line_leads_the_next_member() {
        assert_profile_format(
            "package p\nstruct S {\n  a : A\n  , // c\n  b : B,\n  c : C, // d\n}\n",
            "package p\n\nstruct S {\n  a: A\n  // c\n  b: B\n  c: C // d\n}\n",
            Profile::Typl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn repeated_separator_commas_collapse() {
        let input = "package p\nenum E { A = 0,,, B = 1 }\n";
        assert_eq!(
            formatted(input),
            "package p\n\nenum E {\n  A = 0\n  B = 1\n}\n",
        );
    }

    #[test]
    fn inline_trailing_comment_stays_on_its_line() {
        let input = "package p\nstruct S {\n  a : A   // note\n  b : B\n}\n";
        assert_eq!(
            formatted(input),
            "package p\n\nstruct S {\n  a: A // note\n  b: B\n}\n",
        );
    }

    #[test]
    fn leading_doc_comment_anchors_to_its_definition() {
        let input = "package p\n/// The speed.\ntype Speed: km/h [0.0..250.0]\n";
        assert_eq!(
            formatted(input),
            "package p\n\n/// The speed.\ntype Speed: km/h [0.0..250.0]\n",
        );
    }

    #[test]
    fn collections_and_maps_use_semicolon_space_and_tight_colon() {
        let input = "package p\nstruct S {\n  a : [Speed; 8]\n  b : [Label : Name; 0..32]\n}\n";
        assert_eq!(
            formatted(input),
            "package p\n\nstruct S {\n  a: [Speed; 8]\n  b: [Label: Name; 0..32]\n}\n",
        );
    }

    #[test]
    fn package_and_imports_are_a_contiguous_header() {
        let input = "package p\n\nimport a.B\nimport c.D\n\ntype X: integer [0..1]\n";
        assert_eq!(
            formatted(input),
            "package p\nimport a.B\nimport c.D\n\ntype X: integer [0..1]\n",
        );
    }

    #[test]
    fn source_order_is_never_changed() {
        // `Zebra` is declared before `Alpha`; the formatter must not reorder.
        let input = "package p\ntype Zebra: integer [0..1]\ntype Alpha: integer [0..1]\n";
        assert_eq!(
            formatted(input),
            "package p\n\ntype Zebra: integer [0..1]\n\ntype Alpha: integer [0..1]\n",
        );
        for (input, profile) in [
            (
                "package p\n\ninterface I {\n  signal zebra: A\n  signal alpha: B\n}\n",
                Profile::Ridl,
            ),
            (
                "package p\n\nsystem S {\n  Zebra\n  Alpha\n}\n",
                Profile::Rsdl,
            ),
        ] {
            assert_eq!(
                format(input, profile, &FormatOptions::default()),
                FormatOutcome::Formatted(input.to_string())
            );
        }
    }

    #[test]
    fn already_tight_output_is_idempotent() {
        let input = "package p\n\ntype Speed: km/h [0.0..250.0 step 0.5]\n";
        let once = formatted(input);
        assert_eq!(once, input);
        assert_eq!(formatted(&once), once);
    }

    #[test]
    fn empty_block_body_collapses_to_braces() {
        let input = "package p\nstruct Empty {\n}\n";
        assert_eq!(formatted(input), "package p\n\nstruct Empty {}\n");
    }

    #[test]
    fn block_comment_inside_a_constraint_is_preserved() {
        let input = "package p\ntype Frame: bytes [/* fixed */ 8]\n";
        let out = formatted(input);
        assert!(
            out.contains("/* fixed */"),
            "constraint comment dropped: {out}"
        );
        assert_eq!(out, "package p\n\ntype Frame: bytes [/* fixed */ 8]\n");
        assert_eq!(formatted(&out), out, "not a fixed point");
    }

    #[test]
    fn block_comment_inside_an_array_type_is_preserved() {
        let input = "package p\nstruct S {\n  readings : [Speed; /* per wheel */ 8]\n}\n";
        let out = formatted(input);
        assert!(
            out.contains("/* per wheel */"),
            "array comment dropped: {out}"
        );
        assert_eq!(
            out,
            "package p\n\nstruct S {\n  readings: [Speed; /* per wheel */ 8]\n}\n",
        );
        assert_eq!(formatted(&out), out, "not a fixed point");
    }

    #[test]
    fn block_comment_inside_a_tuple_type_is_preserved() {
        let input = "package p\nstruct S {\n  range : (min: Speed, /* hi */ max: Speed)\n}\n";
        let out = formatted(input);
        assert!(out.contains("/* hi */"), "tuple comment dropped: {out}");
        assert_eq!(
            out,
            "package p\n\nstruct S {\n  range: (min: Speed, /* hi */ max: Speed)\n}\n",
        );
        assert_eq!(formatted(&out), out, "not a fixed point");
    }

    #[test]
    fn line_comment_inside_a_construct_is_preserved() {
        // A line comment inside brackets runs to the end of its line, so the
        // whole array type is emitted verbatim to keep the comment in place.
        let input = "package p\nstruct S {\n  readings : [Speed; // per wheel\n  8]\n}\n";
        let out = formatted(input);
        assert!(out.contains("// per wheel"), "line comment dropped: {out}");
        assert_eq!(
            out,
            "package p\n\nstruct S {\n  readings: [Speed; // per wheel\n  8]\n}\n",
        );
        assert_eq!(formatted(&out), out, "not a fixed point");
    }

    #[test]
    fn comment_among_a_declarations_own_tokens_is_preserved() {
        // A comment between a name and its colon would be dropped by token
        // stitching; the declaration is emitted verbatim instead.
        let input = "package p\nconst X /* note */ : integer = 5\n";
        let out = formatted(input);
        assert!(out.contains("/* note */"), "spine comment dropped: {out}");
        assert_eq!(out, "package p\n\nconst X /* note */ : integer = 5\n");
        assert_eq!(formatted(&out), out, "not a fixed point");
    }

    #[test]
    fn comment_on_the_brace_line_stays_on_the_brace_line() {
        let input = "package p\nunion R {   // result union\n  ok : A\n  err : B\n}\n";
        assert_eq!(
            formatted(input),
            "package p\n\nunion R { // result union\n  ok: A\n  err: B\n}\n",
        );
    }

    fn assert_ridl_member(input: &str, expected: &str) {
        assert_profile_format(
            &format!("package p\ninterface I {{ {input} }}\n"),
            &format!("package p\n\ninterface I {{\n  {expected}\n}}\n"),
            Profile::Ridl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn ridl_struct_preserves_direct_and_array_stream_types() {
        assert_profile_format(
            "package p\nstruct Streams { a: <T> b: [<T>; 1..2] }\n",
            "package p\n\nstruct Streams {\n  a: <T>\n  b: [<T>; 1..2]\n}\n",
            Profile::Ridl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn ridl_streams_render_in_nested_collection_and_optional_positions() {
        assert_profile_format(
            "package p\nstruct S { a : < veh.T >? b : [<K>:<bytes>;1 .. 2] c : (a:<string>,b:[<T>?;2]) }\n",
            "package p\n\nstruct S {\n  a: <veh.T>?\n  b: [<K>: <bytes>; 1..2]\n  c: (a: <string>, b: [<T>?; 2])\n}\n",
            Profile::Ridl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn ridl_stream_comment_keeps_the_type_verbatim() {
        assert_profile_format(
            "package p\nstruct S { a : < T /* element */ > }\n",
            "package p\n\nstruct S {\n  a: < T /* element */ >\n}\n",
            Profile::Ridl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn ridl_interface_header_comment_is_preserved() {
        assert_profile_format(
            "package p\ninterface   I /* header */ { signal s : T }\n",
            "package p\n\ninterface   I /* header */ {\n  signal s: T\n}\n",
            Profile::Ridl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn ridl_signal_payload_init_and_four_timing_forms() {
        for (input, expected) in [
            (
                "signal  speed : Speed = LIMIT @ 10ms",
                "signal speed: Speed = LIMIT @10ms",
            ),
            (
                "signal raw : <SensorFrame> @[ 20ms .. 100ms ]",
                "signal raw: <SensorFrame> @[20ms..100ms]",
            ),
            (
                "signal maximum : integer[0..10] @[ .. 5s ]",
                "signal maximum: integer [0..10] @[..5s]",
            ),
            (
                "signal optional : Speed? @[20ms .. ]",
                "signal optional: Speed? @[20ms..]",
            ),
        ] {
            assert_ridl_member(input, expected);
        }
    }

    #[test]
    fn ridl_event_keeps_lenient_stream_and_init_slots() {
        assert_ridl_member(
            "event  calibrated : <bytes> = DEFAULT_CAL @[ 1ms .. 2ms ]",
            "event calibrated: <bytes> = DEFAULT_CAL @[1ms..2ms]",
        );
    }

    #[test]
    fn ridl_fixed_keeps_lenient_stream_init_and_timing_slots() {
        assert_ridl_member(
            "fixed  region : <string> = REGION_EU @ 1s",
            "fixed region: <string> = REGION_EU @1s",
        );
    }

    #[test]
    fn ridl_command_parameters_optional_return_and_timing() {
        assert_ridl_member(
            "command  upload ( data : <FwBlock>, span : (min:A,max:B), ) : Ack @[ .. 1s ]",
            "command upload(data: <FwBlock>, span: (min: A, max: B)): Ack @[..1s]",
        );
        assert_ridl_member("command  reset ( ) @ 50ms", "command reset() @50ms");
    }

    #[test]
    fn ridl_query_four_return_shapes() {
        for (input, expected) in [
            ("query a ( ) : Speed", "query a(): Speed"),
            (
                "query b( ): (min : Speed,max : Speed,)",
                "query b(): (min: Speed, max: Speed)",
            ),
            ("query c( ): < veh.LogLine >", "query c(): <veh.LogLine>"),
            (
                "query d( ) : CalReport|CalError",
                "query d(): CalReport | CalError",
            ),
        ] {
            assert_ridl_member(input, expected);
        }
    }

    #[test]
    fn ridl_reserved_members_keep_order_and_comments() {
        assert_profile_format(
            "package p\ninterface I { reserved  legacy, // first\n reserved 3 }\n",
            "package p\n\ninterface I {\n  reserved legacy // first\n  reserved 3\n}\n",
            Profile::Ridl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn ridl_empty_internal_interface_and_between_member_comments() {
        assert_profile_format(
            "package p\ninternal   interface Hidden { }\ninterface I { // body\n signal  zebra : A,\n\n // next\n event  alpha : B // trailing\n // end\n}\n",
            "package p\n\ninternal interface Hidden {}\n\ninterface I { // body\n  signal zebra: A\n\n  // next\n  event alpha: B // trailing\n  // end\n}\n",
            Profile::Ridl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn ridl_parameter_return_and_timing_comments_remain_verbatim() {
        assert_ridl_member(
            "command upload(data : A, /* preserve */ more:B,)",
            "command upload(data : A, /* preserve */ more:B,)",
        );
        assert_ridl_member(
            "command c(a:A, // parameter\n b : B)",
            "command c(a:A, // parameter\n b : B)",
        );
        assert_ridl_member(
            "query q(): (a:A, /* return */ b : B)",
            "query q(): (a:A, /* return */ b : B)",
        );
        assert_ridl_member(
            "signal s:T @[1ms /* timing */ .. 2ms]",
            "signal s: T @[1ms /* timing */ .. 2ms]",
        );
    }

    #[test]
    fn ridl_initializer_comment_is_preserved() {
        assert_ridl_member(
            "signal  s : T = /* initializer */ DEFAULT",
            "signal s: T = /* initializer */ DEFAULT",
        );
    }

    #[test]
    fn ridl_attribute_member_uses_timing_then_predicate_block() {
        assert_ridl_member(
            "query  q ( ) : T [ require result>0 ] @ 10ms",
            "query q(): T @10ms [\n    require result > 0\n  ]",
        );
    }

    #[test]
    fn ridl_inline_attribute_padding_assignments_and_flags() {
        assert_ridl_member(
            "signal  target : T [seed=LIMIT,persist,]",
            "signal target: T [ seed = LIMIT, persist ]",
        );
    }

    #[test]
    fn ridl_annotation_pair_has_one_canonical_order() {
        for source in [
            "query q():T [ persist ] @[ .. 5s ]",
            "query q():T @[ .. 5s ] [ persist ]",
        ] {
            assert_ridl_member(source, "query q(): T @[..5s] [ persist ]");
        }
    }

    #[test]
    fn ridl_inline_annotation_comments_stay_with_the_preceding_annotation() {
        for (source, expected) in [
            (
                "query q(): T [persist] /* note */ @10ms",
                "query q(): T @10ms [ persist ] /* note */",
            ),
            (
                "query q(): T @10ms /* note */ [persist]",
                "query q(): T @10ms /* note */ [ persist ]",
            ),
            (
                "query q(): T [persist] // note\n @10ms",
                "query q(): T @10ms [ persist ] // note",
            ),
            (
                "query q(): T @10ms // note\n [persist]",
                "query q(): T @10ms // note\n  [ persist ]",
            ),
            (
                "query q(): T [require result>0] /* note */ @10ms",
                "query q(): T @10ms [\n    require result > 0\n  ] /* note */",
            ),
        ] {
            assert_ridl_member(source, expected);
        }
    }

    #[test]
    fn ridl_colliding_annotation_line_comments_keep_the_member_verbatim() {
        for width in [100, 60, 40] {
            for prefix in [
                "signal  s : T",
                "event  e : T",
                "fixed  f : T = 1",
                "command  c ( ) : T",
                "query  q ( ):T",
            ] {
                for annotation in ["// attribute", "/// attribute"] {
                    for trailing in ["// member", "/* member */", "/* member\nmore */"] {
                        let member =
                            format!("{prefix} [persist] {annotation}\n  @ 10ms {trailing}");
                        assert_profile_format(
                            &format!("package p\ninterface I {{\n  {member}\n}}\n"),
                            &format!("package p\n\ninterface I {{\n  {member}\n}}\n"),
                            Profile::Ridl,
                            &FormatOptions {
                                max_line_length: Some(width),
                            },
                        );
                    }
                }
            }
        }
        assert_profile_format(
            "package p\ninterface I {\n  query  q():T [require ready] // attribute\n  @ 10ms // member\n}\n",
            "package p\n\ninterface I {\n  query  q():T [require ready] // attribute\n  @ 10ms // member\n}\n",
            Profile::Ridl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn ridl_noncolliding_annotation_comments_still_normalize() {
        for comment in ["/* attribute */", "/** attribute */"] {
            assert_profile_format(
                &format!(
                    "package p\ninterface I {{\n  query  q():T [persist] {comment} @ 10ms // member\n}}\n"
                ),
                &format!(
                    "package p\n\ninterface I {{\n  query q(): T @10ms [ persist ] {comment} // member\n}}\n"
                ),
                Profile::Ridl,
                &FormatOptions::default(),
            );
        }
        assert_profile_format(
            "package p\ninterface I {\n  query  q():T @ 10ms // timing\n  [persist] // member\n}\n",
            "package p\n\ninterface I {\n  query q(): T @10ms // timing\n  [ persist ] // member\n}\n",
            Profile::Ridl,
            &FormatOptions::default(),
        );
        assert_profile_format(
            "package p\ninterface I {\n  query  q():T @ 10ms /** timing */ [persist] // member\n}\n",
            "package p\n\ninterface I {\n  query q(): T @10ms /** timing */ [ persist ] // member\n}\n",
            Profile::Ridl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn review_timing_doc_line_comment_keeps_attributes_on_the_next_line() {
        for width in [100, 60, 40] {
            assert_profile_format(
                "package p\ninterface I {\n  query  q():T @ 10ms /// timing\n  [persist] // member\n}\n",
                "package p\n\ninterface I {\n  query q(): T @10ms /// timing\n  [ persist ] // member\n}\n",
                Profile::Ridl,
                &FormatOptions {
                    max_line_length: Some(width),
                },
            );
        }
    }

    #[test]
    fn review_inline_service_colliding_comments_keep_the_member_verbatim() {
        for width in [100, 60, 40] {
            for annotation in ["// attribute", "/// attribute"] {
                for trailing in ["// member", "/* member */", "/* member\nmore */"] {
                    assert_profile_format(
                        &format!(
                            "package p\nservice Control {{\n  query  q():T [persist] {annotation}\n  @ 10ms {trailing}\n}}\n"
                        ),
                        &format!(
                            "package p\n\nservice Control {{\n  query  q():T [persist] {annotation}\n  @ 10ms {trailing}\n}}\n"
                        ),
                        Profile::Ridl,
                        &FormatOptions {
                            max_line_length: Some(width),
                        },
                    );
                }
            }
        }
    }

    #[test]
    fn inline_service_preserves_only_the_colliding_member() {
        for width in [100, 60, 40] {
            for annotation in ["// attribute", "/// attribute"] {
                for trailing in ["// member", "/* member */", "/* member\nmore */"] {
                    let colliding =
                        format!("  query  q():T [persist] {annotation}\n  @ 10ms {trailing}\n");
                    for (before, after) in [
                        ("  signal  s : T\n", "  signal s: T\n"),
                        ("  signal  s : T // note\n", "  signal s: T // note\n"),
                    ] {
                        for (input_members, expected_members) in [
                            (
                                format!("{colliding}{before}"),
                                format!("{colliding}{after}"),
                            ),
                            (
                                format!("{before}{colliding}"),
                                format!("{after}{colliding}"),
                            ),
                        ] {
                            assert_profile_format(
                                &format!("package p\nservice veh.control {{\n{input_members}}}\n"),
                                &format!(
                                    "package p\n\nservice veh.control {{\n{expected_members}}}\n"
                                ),
                                Profile::Ridl,
                                &FormatOptions {
                                    max_line_length: Some(width),
                                },
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn review_inline_service_noncolliding_comments_still_normalize() {
        for width in [100, 60, 40] {
            for comment in ["/* attribute */", "/** attribute */"] {
                assert_profile_format(
                    &format!(
                        "package p\nservice Control {{\n  query  q():T [persist] {comment} @ 10ms // member\n}}\n"
                    ),
                    &format!(
                        "package p\n\nservice Control {{\n  query q(): T @10ms [ persist ] {comment} // member\n}}\n"
                    ),
                    Profile::Ridl,
                    &FormatOptions {
                        max_line_length: Some(width),
                    },
                );
            }
        }
    }

    #[test]
    fn ridl_moved_annotation_comment_does_not_force_attribute_breaking() {
        let comment = "x".repeat(120);
        assert_profile_format(
            &format!("package p\ninterface I {{ query q(): T [persist] /* {comment} */ @10ms }}\n"),
            &format!(
                "package p\n\ninterface I {{\n  query q(): T @10ms [ persist ] /* {comment} */\n}}\n"
            ),
            Profile::Ridl,
            &FormatOptions {
                max_line_length: Some(40),
            },
        );
    }

    #[test]
    fn ridl_other_direct_member_comments_remain_verbatim() {
        assert_ridl_member(
            "query q /* name */ ():T [persist] @10ms",
            "query q /* name */ ():T [persist] @10ms",
        );
        assert_ridl_member(
            "query q():T [persist]\n /* standalone */ @10ms",
            "query q():T [persist]\n /* standalone */ @10ms",
        );
    }

    #[test]
    fn ridl_attribute_values_include_nested_and_empty_lists() {
        assert_ridl_member(
            "query q():T [labels=(A,(B,C,),(),),persist]",
            "query q(): T [ labels = (A, (B, C), ()), persist ]",
        );
    }

    #[test]
    fn ridl_predicates_space_every_operator_and_preserve_parentheses() {
        assert_ridl_member(
            "command set(position:P)[require position!=GearPosition.PARK||currentSpeed==0.0]",
            "command set(position: P) [\n    require position != GearPosition.PARK || currentSpeed == 0.0\n  ]",
        );
        assert_ridl_member(
            "query q():T[require (!engaged&&((a+b*c-d/e%f)>=-1.0))||x==y ensure (result).min+1<=MAX&&status!=State.BAD&&v>0&&w<9]",
            "query q(): T [\n    require (!engaged && ((a + b * c - d / e % f) >= -1.0)) || x == y\n    ensure (result).min + 1 <= MAX && status != State.BAD && v > 0 && w < 9\n  ]",
        );
    }

    #[test]
    fn ridl_predicate_expression_is_unbreakable() {
        let name = "A".repeat(120);
        assert_ridl_member(
            &format!("query q():T [require {name}>0]"),
            &format!("query q(): T [\n    require {name} > 0\n  ]"),
        );
    }

    #[test]
    fn ridl_block_attribute_comments_follow_the_container_rules() {
        assert_ridl_member(
            "query q():T [require x>0, // trailing\n\n // next\n ensure x>=0\n // end\n]",
            "query q(): T [\n    require x > 0 // trailing\n\n    // next\n    ensure x >= 0\n    // end\n  ]",
        );
    }

    #[test]
    fn ridl_comment_inside_an_attribute_keeps_that_attribute_verbatim() {
        assert_ridl_member(
            "query q():T [require  x /* predicate */ >0 ensure result>=0]",
            "query q(): T [\n    require  x /* predicate */ >0\n    ensure result >= 0\n  ]",
        );
    }

    #[test]
    fn ridl_inline_attribute_and_value_comments_remain_verbatim() {
        assert_ridl_member(
            "query q():T [persist, /* block */ labels=(A,B,),]",
            "query q(): T [persist, /* block */ labels=(A,B,),]",
        );
        assert_ridl_member(
            "query q():T [labels=(A, // value\n B)]",
            "query q(): T [labels=(A, // value\n B)]",
        );
    }

    #[test]
    fn ridl_inline_attribute_width_boundaries() {
        for width in [100, 60] {
            let options = if width == 100 {
                FormatOptions::default()
            } else {
                FormatOptions {
                    max_line_length: Some(width),
                }
            };
            for columns in [width - 1, width, width + 1] {
                let name = "a".repeat(columns - "  signal s: T [  ]".chars().count());
                let inline = format!("  signal s: T [ {name} ]");
                assert_eq!(inline.chars().count(), columns);
                let member = if columns <= width {
                    inline.clone()
                } else {
                    format!("  signal s: T [\n    {name}\n  ]")
                };
                assert_profile_format(
                    &format!("package p\ninterface I {{\n{inline}\n}}\n"),
                    &format!("package p\n\ninterface I {{\n{member}\n}}\n"),
                    Profile::Ridl,
                    &options,
                );
            }
        }
    }

    #[test]
    fn ridl_attribute_value_list_width_boundaries() {
        for width in [100, 60] {
            let options = if width == 100 {
                FormatOptions::default()
            } else {
                FormatOptions {
                    max_line_length: Some(width),
                }
            };
            for columns in [width - 1, width, width + 1] {
                let name = "A".repeat(columns - "    labels = (, B)".chars().count());
                let inline = format!("    labels = ({name}, B)");
                assert_eq!(inline.chars().count(), columns);
                let value = if columns <= width {
                    inline.clone()
                } else {
                    format!("    labels = (\n      {name},\n      B\n    )")
                };
                assert_profile_format(
                    &format!(
                        "package p\ninterface I {{\n  query q():T [require ready\n{inline}\n]\n}}\n"
                    ),
                    &format!(
                        "package p\n\ninterface I {{\n  query q(): T [\n    require ready\n{value}\n  ]\n}}\n"
                    ),
                    Profile::Ridl,
                    &options,
                );
            }
        }
    }

    #[test]
    fn ridl_nested_attribute_value_lists_break_outer_then_inner() {
        let name = "A".repeat(40);
        assert_profile_format(
            &format!(
                "package p\ninterface I {{ query q():T[require ready labels=(({name},B),C)] }}\n"
            ),
            &format!(
                "package p\n\ninterface I {{\n  query q(): T [\n    require ready\n    labels = (\n      (\n        {name},\n        B\n      ),\n      C\n    )\n  ]\n}}\n"
            ),
            Profile::Ridl,
            &FormatOptions {
                max_line_length: Some(40),
            },
        );
    }

    #[test]
    fn ridl_full_width_example_breaks_attributes_then_return_and_stops() {
        assert_profile_format(
            "package p\ninterface I { query getSpeedHistory(window: Duration, mode: Mode): (min: Speed, max: Speed, avg: Speed) @[..100ms] [ labels = (A, B) ] }\n",
            "package p\n\ninterface I {\n  query getSpeedHistory(window: Duration, mode: Mode): (\n    min: Speed,\n    max: Speed,\n    avg: Speed\n  ) @[..100ms] [\n    labels = (A, B)\n  ]\n}\n",
            Profile::Ridl,
            &FormatOptions {
                max_line_length: Some(60),
            },
        );
    }

    #[test]
    fn ridl_attribute_trailing_comments_do_not_force_value_breaks() {
        let comment = "x".repeat(120);
        assert_profile_format(
            &format!(
                "package p\ninterface I {{ query q():T [require ready\nlabels=(A,B) // {comment}\n] }}\n"
            ),
            &format!(
                "package p\n\ninterface I {{\n  query q(): T [\n    require ready\n    labels = (A, B) // {comment}\n  ]\n}}\n"
            ),
            Profile::Ridl,
            &FormatOptions {
                max_line_length: Some(40),
            },
        );
    }

    #[test]
    fn ridl_unlimited_width_keeps_attribute_and_value_lists_inline() {
        let name = "A".repeat(180);
        assert_profile_format(
            &format!("package p\ninterface I {{ query q():T[labels=({name},B),persist] }}\n"),
            &format!(
                "package p\n\ninterface I {{\n  query q(): T [ labels = ({name}, B), persist ]\n}}\n"
            ),
            Profile::Ridl,
            &FormatOptions {
                max_line_length: None,
            },
        );
    }

    #[test]
    fn ridl_attribute_width_one_keeps_the_tree_and_fixed_point() {
        assert_profile_format(
            "package p\ninterface I { query q():T[labels=(A,B)] }\n",
            "package p\n\ninterface I {\n  query q(): T [\n    labels = (\n      A,\n      B\n    )\n  ]\n}\n",
            Profile::Ridl,
            &FormatOptions {
                max_line_length: Some(1),
            },
        );
    }

    #[test]
    fn rsdl_attribute_renderer_tightens_dotted_keys_before_body_routing() {
        let input = "package p\ncomponent C [ linux . realtime, linux . cpuset=(2,3,), ] {}\n";
        let expected_attributes = "[ linux.realtime, linux.cpuset = (2, 3) ]";
        let render = |source: &str| {
            let parse = ridl_syntax::parse(source, Profile::Rsdl);
            assert!(parse.errors().is_empty(), "{:?}", parse.errors());
            let attributes = parse
                .syntax()
                .descendants()
                .find(|n| n.kind() == SyntaxKind::AttrBlock)
                .unwrap();
            format_element(&attributes, 0, &FormatOptions::default()).join("\n")
        };
        assert_eq!(render(input), expected_attributes);
        let expected = format!("package p\ncomponent C {expected_attributes} {{}}\n");
        assert_eq!(
            render(&expected),
            expected_attributes,
            "attribute fixed point"
        );
        assert_eq!(
            crate::test_invariants::syntax_structure(input, Profile::Rsdl),
            crate::test_invariants::syntax_structure(&expected, Profile::Rsdl)
        );
        assert_eq!(
            crate::test_invariants::content_tokens(input, Profile::Rsdl),
            crate::test_invariants::content_tokens(&expected, Profile::Rsdl)
        );
    }

    #[test]
    fn review_header_line_comments_keep_the_opening_brace_on_a_new_line() {
        for header in ["interface I", "service S"] {
            assert_profile_format(
                &format!("package p\n{header} /** header */ {{ signal s:T }}\n"),
                &format!("package p\n\n{header} /** header */ {{\n  signal s: T\n}}\n"),
                Profile::Ridl,
                &FormatOptions::default(),
            );
            assert_profile_format(
                &format!("package p\n{header} // header\n{{ signal s:T }}\n"),
                &format!("package p\n\n{header} // header\n{{\n  signal s: T\n}}\n"),
                Profile::Ridl,
                &FormatOptions::default(),
            );
            assert_profile_format(
                &format!("package p\n{header} /// header\n{{}}\n"),
                &format!("package p\n\n{header} /// header\n{{}}\n"),
                Profile::Ridl,
                &FormatOptions::default(),
            );
        }
        assert_profile_format(
            "package p\nstruct S // header\n{ x:integer }\n",
            "package p\n\nstruct S // header\n{\n  x: integer\n}\n",
            Profile::Typl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn review_separator_comments_remain_separate_in_bodies_and_attributes() {
        for header in ["interface I", "service S"] {
            assert_profile_format(
                &format!(
                    "package p\n{header} {{ signal a:T // first\n , /* second\nthird */\n signal b:U }}\n"
                ),
                &format!(
                    "package p\n\n{header} {{\n  signal a: T // first\n  /* second\nthird */\n  signal b: U\n}}\n"
                ),
                Profile::Ridl,
                &FormatOptions::default(),
            );
        }
        assert_ridl_member(
            "query q():T [require ready // first\n , /* second\nthird */\n ensure result]",
            "query q(): T [\n    require ready // first\n    /* second\nthird */\n    ensure result\n  ]",
        );
    }

    #[test]
    fn review_separator_lines_preserve_only_source_blank_lines() {
        for (separator, gap) in [("\n,\n", ""), ("\n\n,\n", "\n"), ("\n,\n\n", "\n")] {
            assert_ridl_member(
                &format!("query q():T [require ready{separator}ensure result]"),
                &format!("query q(): T [\n    require ready\n{gap}    ensure result\n  ]"),
            );
        }
        for separator in ["\n\n,", "\n,\n\n"] {
            assert_ridl_member(
                &format!("query q():T [require ready{separator} /* next */\nensure result]"),
                "query q(): T [\n    require ready\n\n    /* next */\n    ensure result\n  ]",
            );
        }
    }

    #[test]
    fn review_ensure_alone_forces_block_layout() {
        assert_ridl_member(
            "query q():T [ensure result>0]",
            "query q(): T [\n    ensure result > 0\n  ]",
        );
    }

    #[test]
    fn review_commented_value_list_in_a_predicate_block_is_preserved() {
        assert_ridl_member(
            "query q():T [require ready labels=(A, // value\n B)]",
            "query q(): T [\n    require ready\n    labels=(A, // value\n B)\n  ]",
        );
    }

    #[test]
    fn review_commented_parameter_and_return_fallback_is_limited_to_the_subtree() {
        assert_ridl_member(
            "query  q(a:A, /* parameter */ b : B) : T [persist] @ 10ms",
            "query q(a:A, /* parameter */ b : B): T @10ms [ persist ]",
        );
        assert_ridl_member(
            "query  q(): (a:A, /* return */ b : B) [persist] @ 10ms",
            "query q(): (a:A, /* return */ b : B) @10ms [ persist ]",
        );
    }

    #[test]
    fn review_multiline_annotation_comment_keeps_the_whole_member_verbatim() {
        assert_ridl_member(
            "query  q():T [persist] /* two\n lines */ @ 10ms",
            "query  q():T [persist] /* two\n lines */ @ 10ms",
        );
    }

    #[test]
    fn ridl_broken_attribute_block_returns_parse_errors() {
        assert!(matches!(
            format(
                "package p\ninterface I { query q():T [ require ] }\n",
                Profile::Ridl,
                &FormatOptions::default()
            ),
            FormatOutcome::ParseErrors(_)
        ));
    }

    #[test]
    fn ridl_broken_interface_returns_parse_errors() {
        assert!(matches!(
            format(
                "package p\ninterface I { signal s: T\n",
                Profile::Ridl,
                &FormatOptions::default()
            ),
            FormatOutcome::ParseErrors(_)
        ));
    }

    /// The formatter prints a string literal as the source writes it, so no
    /// escape is decoded or rewritten.
    #[test]
    fn a_string_literal_keeps_its_source_spelling() {
        let literal = r#""\"\\\/\b\f\n\r\t\u0041\uD83D\uDE00\u0000""#;
        let input = format!("package p\n\nconst A: string = {literal}\n");
        let FormatOutcome::Formatted(output) =
            format(&input, Profile::Typl, &FormatOptions::default())
        else {
            panic!("the input parses");
        };
        assert!(output.contains(literal), "{output}");
    }

    #[test]
    fn ridl_broken_services_return_parse_errors() {
        for input in [
            "package p\nservice S: First Second\n",
            "package p\nservice S: \n",
            "package p\nservice S { signal s: T\n",
        ] {
            let parsed = ridl_syntax::parse(input, Profile::Ridl);
            assert!(!parsed.errors().is_empty(), "the fixture must be malformed");
            assert_eq!(
                format(input, Profile::Ridl, &FormatOptions::default()),
                FormatOutcome::ParseErrors(parsed.errors().to_vec()),
                "malformed services retain the original diagnostics",
            );
        }
    }

    #[test]
    fn ridl_named_services_keep_required_commas_and_remove_trailing_commas() {
        for source in [
            "service Doors : DoorControl, DiagBlock",
            "service Doors : DoorControl, DiagBlock,",
        ] {
            assert_profile_format(
                &format!("package p\n{source}\n"),
                "package p\n\nservice Doors: DoorControl, DiagBlock\n",
                Profile::Ridl,
                &FormatOptions::default(),
            );
        }
    }

    #[test]
    fn ridl_named_service_shape_list_breaks_after_the_colon() {
        for source in [
            "service Composite : DoorControl, MotorControl",
            "service Composite : DoorControl, MotorControl,",
        ] {
            assert_profile_format(
                &format!("package p\n{source} // shapes\n"),
                "package p\n\nservice Composite:\n  DoorControl,\n  MotorControl // shapes\n",
                Profile::Ridl,
                &FormatOptions {
                    max_line_length: Some(40),
                },
            );
        }
    }

    #[test]
    fn ridl_service_shape_list_obeys_the_exact_width_and_off() {
        let inline = "service S: Alpha, Beta";
        for width in [Some(inline.chars().count()), None] {
            assert_profile_format(
                &format!("package p\n{inline}, // trailing comment beyond the width\n"),
                &format!("package p\n\n{inline} // trailing comment beyond the width\n"),
                Profile::Ridl,
                &FormatOptions {
                    max_line_length: width,
                },
            );
        }
        assert_profile_format(
            &format!("package p\n{inline}\n"),
            "package p\n\nservice S:\n  Alpha,\n  Beta\n",
            Profile::Ridl,
            &FormatOptions {
                max_line_length: Some(inline.chars().count() - 1),
            },
        );
    }

    #[test]
    fn ridl_service_shape_list_with_a_comment_remains_verbatim() {
        for source in [
            "service Doors : DoorControl, /* shape */ DiagBlock,",
            "service Doors : DoorControl, // shape\n DiagBlock,",
            "service Doors : veh /* path */ . DoorControl, DiagBlock,",
        ] {
            assert_profile_format(
                &format!("package p\n{source}\n"),
                &format!("package p\n\n{source}\n"),
                Profile::Ridl,
                &FormatOptions {
                    max_line_length: Some(40),
                },
            );
        }
    }

    #[test]
    fn ridl_inline_service_reuses_member_layout_and_comments() {
        for comma in ["", ","] {
            assert_profile_format(
                &format!(
                    "package p\nservice Cabin {{ signal  temperature : Temperature @[ 1s .. 10s ]{comma}\n // callable\n command setTarget(t : Temperature) [require t>0] @10ms{comma} }}\n"
                ),
                "package p\n\nservice Cabin {\n  signal temperature: Temperature @[1s..10s]\n  // callable\n  command setTarget(t: Temperature) @10ms [\n    require t > 0\n  ]\n}\n",
                Profile::Ridl,
                &FormatOptions::default(),
            );
        }
        assert_profile_format(
            "package p\nservice Empty {}\n",
            "package p\n\nservice Empty {}\n",
            Profile::Ridl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn ridl_inline_service_keeps_header_and_brace_comments() {
        assert_profile_format(
            "package p\nservice  Body /* header */ { // brace\n signal s:T }\n",
            "package p\n\nservice  Body /* header */ { // brace\n  signal s: T\n}\n",
            Profile::Ridl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn a_directive_after_the_opening_bracket_stays_on_the_declaration_line() {
        // A plain comment there leads the first attribute, as before lint
        // directives.
        assert_profile_format(
            "package p\ninterface I {\n  command c(x: X) [ // lint: allow x -- r\n    require x > 0\n  ]\n}\n",
            "package p\n\ninterface I {\n  command c(x: X) [ // lint: allow x -- r\n    require x > 0\n  ]\n}\n",
            Profile::Ridl,
            &FormatOptions::default(),
        );
        assert_profile_format(
            "package p\ninterface I {\n  command c(x: X) [ // c\n    require x > 0\n  ]\n}\n",
            "package p\n\ninterface I {\n  command c(x: X) [\n    // c\n    require x > 0\n  ]\n}\n",
            Profile::Ridl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn a_brace_directive_stays_on_the_first_line_of_a_broken_header() {
        assert_profile_format(
            "package p\ncomponent Backend [ external ] { // lint: allow x -- r\n  requires X\n}\n",
            "package p\n\ncomponent Backend [ // lint: allow x -- r\n  external\n] {\n  requires X\n}\n",
            Profile::Rsdl,
            &FormatOptions {
                max_line_length: Some(20),
            },
        );
    }

    #[test]
    fn a_directive_after_a_member_on_the_first_line_moves_to_the_brace_line() {
        // The first directive moves; the member's own directive, with the same
        // text, stays with its member.
        assert_width_format(
            "package p\nstruct S { a: A // lint: allow x -- r\n  b: B // lint: allow x -- r\n}\n",
            "package p\n\nstruct S { // lint: allow x -- r\n  a: A\n  b: B // lint: allow x -- r\n}\n",
            &FormatOptions::default(),
        );
        assert_width_format(
            "package p\nstruct S { a: A // note\n  b: B\n}\n",
            "package p\n\nstruct S {\n  a: A // note\n  b: B\n}\n",
            &FormatOptions::default(),
        );
    }

    #[test]
    fn a_directive_after_a_second_member_on_a_line_trails_the_first_member() {
        // The directive names `a`, the outermost declaration starting on its
        // line; a plain comment there stays with `b`.
        assert_width_format(
            "package p\nstruct S {\n  a: A, b: B // lint: allow x -- r\n  c: C, d: D // note\n}\n",
            "package p\n\nstruct S {\n  a: A // lint: allow x -- r\n  b: B\n  c: C\n  d: D // note\n}\n",
            &FormatOptions::default(),
        );
    }

    #[test]
    fn a_directive_after_a_machine_block_trails_the_machine() {
        // A plain comment after a machine block leads the next member; a
        // directive after a single-line machine names that machine.
        assert_profile_format(
            "package p\ndeployment D for S {\n  machine A { First } // lint: allow x -- r\n  machine B { Second } // note\n  machine C {}\n}\n",
            "package p\n\ndeployment D for S {\n  machine A { // lint: allow x -- r\n    First\n  }\n  machine B {\n    Second\n  }\n  // note\n  machine C {}\n}\n",
            Profile::Rsdl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn a_directive_after_a_member_that_spans_lines_stays_on_its_last_line() {
        // The directive names no declaration before formatting, so the member
        // keeps its source layout and the directive stays on its last line,
        // where it still names none: it does not lead `b`, and the member is
        // not joined into one line.
        assert_width_format(
            "package p\nstruct S {\n  a: (x: A,\n    y: B) // lint: allow missing-docs -- s\n  b: B\n}\n",
            "package p\n\nstruct S {\n  a: (x: A,\n    y: B) // lint: allow missing-docs -- s\n  b: B\n}\n",
            &FormatOptions::default(),
        );
        // The same after a block comment that spans lines: no declaration
        // starts on the directive's line.
        assert_width_format(
            "package p\nstruct S {\n  a: A /* x\n  y */ // lint: allow missing-docs -- s\n  b: B\n}\n",
            "package p\n\nstruct S {\n  a: A /* x\n  y */ // lint: allow missing-docs -- s\n  b: B\n}\n",
            &FormatOptions::default(),
        );
        // The same on the line of a block comment that leads the next
        // member: the directive stays on that comment's line.
        assert_width_format(
            "package p\nstruct S {\n  a: A\n  /* c */ // lint: allow missing-docs -- s\n  b: B\n}\n",
            "package p\n\nstruct S {\n  a: A\n  /* c */ // lint: allow missing-docs -- s\n  b: B\n}\n",
            &FormatOptions::default(),
        );
        // A plain comment there leads the next member, as before.
        assert_width_format(
            "package p\nstruct S {\n  a: (x: A,\n    y: B) // note\n  b: B\n}\n",
            "package p\n\nstruct S {\n  a: (x: A, y: B) // note\n  b: B\n}\n",
            &FormatOptions::default(),
        );
    }

    #[test]
    fn a_directive_after_a_member_that_spans_lines_stays_with_the_next_member() {
        // `a` ends on the directive's line but starts earlier; the directive
        // names `b`, the declaration starting on its line.
        assert_width_format(
            "package p\nstruct S {\n  a: (x: A,\n    y: B), b: B // lint: allow missing-docs -- s\n}\n",
            "package p\n\nstruct S {\n  a: (x: A, y: B)\n  b: B // lint: allow missing-docs -- s\n}\n",
            &FormatOptions::default(),
        );
    }

    #[test]
    fn a_directive_after_an_attribute_on_the_first_line_moves_to_the_bracket_line() {
        // The directive names `c`; a plain comment there stays with the
        // attribute.
        assert_profile_format(
            "package p\ninterface I {\n  command c(x: u32) [require x > 0, // lint: allow missing-docs -- s\n    ensure x > 1]\n}\n",
            "package p\n\ninterface I {\n  command c(x: u32) [ // lint: allow missing-docs -- s\n    require x > 0\n    ensure x > 1\n  ]\n}\n",
            Profile::Ridl,
            &FormatOptions::default(),
        );
        assert_profile_format(
            "package p\ninterface I {\n  command c(x: u32) [require x > 0, // note\n    ensure x > 1]\n}\n",
            "package p\n\ninterface I {\n  command c(x: u32) [\n    require x > 0 // note\n    ensure x > 1\n  ]\n}\n",
            Profile::Ridl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn a_directive_trails_the_first_member_of_its_own_line() {
        // A line comment ends the line before `b`; a block comment that spans
        // lines ends the line before `d`.
        assert_width_format(
            "package p\nstruct S {\n  a: A // note\n  b: B, c: C // lint: allow missing-docs -- s\n  d: D /* x\n  y */ e: E, f: F // lint: allow missing-docs -- t\n}\n",
            "package p\n\nstruct S {\n  a: A // note\n  b: B // lint: allow missing-docs -- s\n  c: C\n  d: D /* x\n  y */\n  e: E // lint: allow missing-docs -- t\n  f: F\n}\n",
            &FormatOptions::default(),
        );
    }

    #[test]
    fn a_line_comment_starts_outside_strings_and_block_comments() {
        let start = |line: &str| line_comment_start(line, &mut false);
        assert_eq!(start("x = 1 // c"), Some(6));
        assert_eq!(start("x = \"a//b\" // c"), Some(11));
        assert_eq!(start("x = \"a\\\"//b\""), None);
        assert_eq!(start("/* a // b */ x // c"), Some(15));
        assert_eq!(start("/* a // b"), None);
        assert_eq!(start("x = 1"), None);

        // A block comment opened on an earlier line hides a `//` until it
        // closes.
        let mut in_block = false;
        assert_eq!(line_comment_start("x: X /* see", &mut in_block), None);
        assert!(in_block);
        assert_eq!(line_comment_start("https://a // b", &mut in_block), None);
        assert!(in_block);
        assert_eq!(
            line_comment_start("end */ y: Y // c", &mut in_block),
            Some(12)
        );
        assert!(!in_block);
    }

    #[test]
    fn a_line_inside_a_block_comment_counts_toward_the_line_width() {
        // The tuple type is kept verbatim because of its block comment. The
        // comment's second line holds `//` before the comment closes, so that
        // `//` does not start a line comment: the whole line counts toward
        // the width, and the attribute list after it breaks. Both renderers
        // carry the open block comment from one line to the next.
        assert_ridl_member(
            "signal s: (a: integer /* note\n      a block comment line // with a marker inside it */, b: integer) [seed = LIMIT, persist, history = 4]",
            "signal s: (a: integer /* note\n      a block comment line // with a marker inside it */, b: integer) [\n        seed = LIMIT\n        persist\n        history = 4\n      ]",
        );
    }

    #[test]
    fn a_comment_kept_verbatim_does_not_count_toward_the_line_width() {
        // The tuple with a comment is kept verbatim; the comment does not make
        // the parameter list break, so the first pass is a fixed point.
        assert_profile_format(
            "package p\ninterface I {\n  query getMinMax(window: Duration): ( // lint: allow x -- r\n    min: Speed,\n    max: Speed\n  )\n}\n",
            "package p\n\ninterface I {\n  query getMinMax(window: Duration): ( // lint: allow x -- r\n    min: Speed,\n    max: Speed\n  )\n}\n",
            Profile::Ridl,
            &FormatOptions {
                max_line_length: Some(45),
            },
        );
    }

    #[test]
    fn ridl_services_golden_preserves_structure_and_comments() {
        assert_profile_format(
            include_str!("../test_data/input/services.ridl"),
            include_str!("../test_data/formatted/services.ridl"),
            Profile::Ridl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn ridl_attributes_golden_preserves_structure_and_comments() {
        assert_profile_format(
            include_str!("../test_data/input/attributes.ridl"),
            include_str!("../test_data/formatted/attributes.ridl"),
            Profile::Ridl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn ridl_interface_golden_preserves_structure_and_comments() {
        assert_profile_format(
            include_str!("../test_data/input/interface.ridl"),
            include_str!("../test_data/formatted/interface.ridl"),
            Profile::Ridl,
            &FormatOptions::default(),
        );
    }

    #[test]
    fn ridl_parameter_and_tuple_return_width_boundaries() {
        for width in [100, 60] {
            let options = if width == 100 {
                FormatOptions::default()
            } else {
                FormatOptions {
                    max_line_length: Some(width),
                }
            };
            for columns in [width - 1, width, width + 1] {
                for is_return in [false, true] {
                    let prefix = if is_return {
                        "  query q(): "
                    } else {
                        "  command c"
                    };
                    let fixed = format!("{prefix}(a: , b: B)");
                    let name = "A".repeat(columns - fixed.chars().count());
                    let inline = format!("{prefix}(a: {name}, b: B)");
                    assert_eq!(inline.chars().count(), columns);
                    let member = if columns <= width {
                        inline.clone()
                    } else {
                        format!("{prefix}(\n    a: {name},\n    b: B\n  )")
                    };
                    assert_profile_format(
                        &format!("package p\ninterface I {{\n{inline}\n}}\n"),
                        &format!("package p\n\ninterface I {{\n{member}\n}}\n"),
                        Profile::Ridl,
                        &options,
                    );
                }
            }
        }
    }

    #[test]
    fn ridl_breaks_tuple_return_before_parameters_and_remeasures() {
        let input = "package p\ninterface I { query getSpeedHistory(window: Duration, mode: Mode): (min: Speed, max: Speed, avg: Speed) @[..100ms] }\n";
        let expected = "package p\n\ninterface I {\n  query getSpeedHistory(window: Duration, mode: Mode): (\n    min: Speed,\n    max: Speed,\n    avg: Speed\n  ) @[..100ms]\n}\n";
        assert_profile_format(
            input,
            expected,
            Profile::Ridl,
            &FormatOptions {
                max_line_length: Some(60),
            },
        );
        let expected = "package p\n\ninterface I {\n  query getSpeedHistory(\n    window: Duration,\n    mode: Mode\n  ): (\n    min: Speed,\n    max: Speed,\n    avg: Speed\n  ) @[..100ms]\n}\n";
        assert_profile_format(
            input,
            expected,
            Profile::Ridl,
            &FormatOptions {
                max_line_length: Some(40),
            },
        );
    }

    /// Every width fixture pins its rendering, fixed point, and full tree and
    /// content streams. Comments participate in the content stream only.
    fn assert_width_format(input: &str, expected: &str, options: &FormatOptions) {
        assert_profile_format(input, expected, Profile::Typl, options);
    }

    fn assert_profile_format(
        input: &str,
        expected: &str,
        profile: Profile,
        options: &FormatOptions,
    ) {
        let outcome = format(input, profile, options);
        assert_eq!(outcome, FormatOutcome::Formatted(expected.to_string()));
        assert_eq!(
            format(expected, profile, options),
            outcome,
            "not a fixed point"
        );
        assert_eq!(
            crate::test_invariants::syntax_structure(input, profile),
            crate::test_invariants::syntax_structure(expected, profile),
            "structure changed"
        );
        assert_eq!(
            crate::test_invariants::content_tokens(input, profile),
            crate::test_invariants::content_tokens(expected, profile),
            "content changed"
        );
    }

    #[test]
    fn tuple_width_boundaries_include_indentation() {
        for width in [100, 60] {
            let options = if width == 100 {
                FormatOptions::default()
            } else {
                FormatOptions {
                    max_line_length: Some(width),
                }
            };
            for columns in [width - 1, width, width + 1] {
                // The fixed part of this line has 19 characters, without A.
                let name = "A".repeat(columns - 19);
                let inline = format!("  pair: (a: {name}, b: B)");
                assert_eq!(inline.chars().count(), columns);
                let input = format!("package p\nstruct S {{\n{inline}\n}}\n");
                let field = if columns <= width {
                    inline
                } else {
                    format!("  pair: (\n    a: {name},\n    b: B\n  )")
                };
                let expected = format!("package p\n\nstruct S {{\n{field}\n}}\n");
                assert_width_format(&input, &expected, &options);
            }
        }
    }

    #[test]
    fn collection_tuples_break_and_keep_the_collection_suffix() {
        let options = FormatOptions {
            max_line_length: Some(20),
        };
        for (input, expected) in [
            (
                "package p\nstruct S { readings: [(a: A, b: B); 8] }\n",
                "package p\n\nstruct S {\n  readings: [(\n    a: A,\n    b: B\n  ); 8]\n}\n",
            ),
            (
                "package p\nstruct S { readings: [Key: (a: A, b: B); 8] }\n",
                "package p\n\nstruct S {\n  readings: [Key: (\n    a: A,\n    b: B\n  ); 8]\n}\n",
            ),
            (
                "package p\nstruct S { readings: (a: A, b: B)? }\n",
                "package p\n\nstruct S {\n  readings: (\n    a: A,\n    b: B\n  )?\n}\n",
            ),
        ] {
            assert_width_format(input, expected, &options);
        }
    }

    #[test]
    fn break_candidate_search_skips_unbreakable_lines() {
        for count in [64, 128, 256] {
            let fields = (0..count)
                .map(|i| format!("f{i}: (x{}: integer, y: boolean)", "A".repeat(90)))
                .collect::<Vec<_>>()
                .join(", ");
            let source = format!("package p\nstruct S {{ t: ({fields}) }}\n");
            let parse = ridl_syntax::parse(&source, Profile::Typl);
            assert!(parse.errors().is_empty(), "{:?}", parse.errors());
            let field = parse
                .syntax()
                .descendants()
                .find(|node| node.kind() == SyntaxKind::FieldDef)
                .unwrap();
            let layout = format_field_def(&field);
            for broken_count in [0, count / 2, count] {
                // Break the outer tuple and a prefix of its nested tuples.
                // Long identifiers cannot break, but later tuples still can.
                let broken = (0..=broken_count).collect();
                let mut rendered = Rendering::default();
                rendered.push("  ");
                rendered.layout(&layout, &broken, false);
                assert_eq!(
                    rendered.last_candidates.as_slice().iter().flatten().count(),
                    count - broken_count
                );
                assert_eq!(
                    rendered.last_candidates.probes.get(),
                    rendered.last_candidates.len(),
                    "a slice scan must count every visited entry"
                );
                rendered.last_candidates.probes.set(0);
                if broken_count < count {
                    assert_eq!(rendered.last_candidates[0], None);
                    assert_eq!(rendered.last_candidates.probes.get(), 1);
                }
                rendered.last_candidates.probes.set(0);
                let expected = (broken_count < count).then_some(broken_count + 1);
                assert_eq!(rendered.break_candidate(100), expected);
                let checks = rendered.last_candidates.probes.get();
                let lines = rendered.text.lines().count();
                assert!(
                    checks <= lines,
                    "candidate search made {checks} collection probes across {lines} lines for {count} fields"
                );
            }
        }
    }

    #[test]
    fn indexed_candidate_reads_accumulate_probes() {
        let mut rendered = Rendering::default();
        rendered.record_candidate(17);
        rendered.push("\n\n");
        rendered.record_candidate(31);
        assert_eq!(rendered.last_candidates.probes.get(), 0);

        for (line, total) in [(2, 1), (0, 2), (2, 3), (1, 4)] {
            let _ = rendered.last_candidates[line];
            assert_eq!(rendered.last_candidates.probes.get(), total);
        }
    }

    #[test]
    fn indexed_candidate_reads_keep_line_identity() {
        let mut rendered = Rendering::default();
        rendered.record_candidate(17);
        rendered.push("\n\n");
        rendered.record_candidate(31);

        assert_eq!(rendered.last_candidates[2], Some(31));
        assert_eq!(rendered.last_candidates[0], Some(17));
        assert_eq!(rendered.last_candidates[1], None);
    }

    #[test]
    fn incremental_rendering_matches_reference_over_the_parser_corpus() {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ridl-syntax/test_data/parser/ok");
        let mut profiles = [false; 3];
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            let (profile, index) = match path.extension().and_then(|extension| extension.to_str()) {
                Some("typl") => (Profile::Typl, 0),
                Some("ridl") => (Profile::Ridl, 1),
                Some("rsdl") => (Profile::Rsdl, 2),
                _ => continue,
            };
            profiles[index] = true;
            let source = std::fs::read_to_string(&path).unwrap();
            for width in [None, Some(1), Some(20), Some(40), Some(60), Some(100)] {
                // render_layout compares every production rendering against the
                // old renderer in unit tests, including this corpus traversal.
                assert!(
                    matches!(
                        format(
                            &source,
                            profile,
                            &FormatOptions {
                                max_line_length: width
                            }
                        ),
                        FormatOutcome::Formatted(_)
                    ),
                    "{}",
                    path.display()
                );
            }
        }
        assert_eq!(profiles, [true; 3]);
    }

    #[test]
    fn incremental_rewinds_keep_prefix_candidates_and_line_context() {
        fn generated(seed: &mut u64, depth: usize) -> Layout {
            *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let choice = (*seed >> 32) as usize;
            if depth == 0 {
                return Layout::Text(
                    ["abc", "  é界", "long_identifier", "  ", "x\n   y", ""][choice % 6].into(),
                );
            }
            match choice % 7 {
                0 => Layout::Concat(vec![generated(seed, depth - 1), generated(seed, depth - 1)]),
                1 => Layout::Tuple(vec![generated(seed, depth - 1), generated(seed, depth - 1)]),
                2 => Layout::Shapes(vec!["LongShape".into(), "OtherShape".into()]),
                3 => Layout::Concat(vec![
                    generated(seed, depth - 1),
                    Layout::LineBreak,
                    generated(seed, depth - 1),
                ]),
                4 => Layout::TrailingComment(
                    ["/* note */", "/* a\n b */", "// long comment"][choice % 3].into(),
                ),
                5 => Layout::Attributes {
                    force_block: choice & 8 != 0,
                    blocks: vec![AttributeLayout {
                        gap_blank: false,
                        leading: vec![PendingComment {
                            text: "/* leading */".into(),
                            blank_before: false,
                        }],
                        blank_before_node: choice & 16 != 0,
                        layout: Some(generated(seed, depth - 1)),
                        trailing: vec!["/* trailing */".into()],
                    }],
                },
                _ => Layout::Concat(vec![Layout::Tuple(vec![]), generated(seed, depth - 1)]),
            }
        }
        let mut seed = 1;
        for _ in 0..512 {
            let layout = generated(&mut seed, 4);
            for indent in [0, 1, 3] {
                for width in [
                    None,
                    Some(0),
                    Some(1),
                    Some(12),
                    Some(20),
                    Some(40),
                    Some(100),
                ] {
                    render_layout(
                        &layout,
                        indent,
                        &FormatOptions {
                            max_line_length: width,
                        },
                    );
                }
            }
        }
    }

    #[test]
    fn nested_tuple_rendering_does_not_repeat_the_whole_declaration() {
        for count in [64, 128, 256] {
            let fields = (0..count)
                .map(|i| format!("f{i}: (x{}: integer, y: boolean)", "A".repeat(90)))
                .collect::<Vec<_>>()
                .join(", ");
            let source = format!("package p\nstruct S {{ t: ({fields}) }}\n");
            let parsed = ridl_syntax::parse(&source, Profile::Typl);
            assert!(parsed.errors().is_empty());
            let field = parsed
                .syntax()
                .descendants()
                .find(|node| node.kind() == SyntaxKind::FieldDef)
                .unwrap();
            let layout = format_field_def(&field);
            RENDER_WORK.with(|work| work.set(0));
            let lines = render_layout(&layout, 1, &FormatOptions::default());
            let work = RENDER_WORK.with(std::cell::Cell::get);
            let output_characters: usize = lines.iter().map(|line| line.chars().count()).sum();
            assert!(
                work >= output_characters,
                "work counter missed emitted output"
            );
            assert_eq!(lines.len(), 4 * count + 2);
            assert!(
                work <= source.len() * 8,
                "rendering work {work} exceeds the bound for {} source bytes and {count} fields",
                source.len()
            );
        }
    }

    #[test]
    fn large_nested_tuples_keep_canonical_output_and_invariants() {
        let mut fields = Vec::new();
        let mut expected = String::from("package p\n\n// nested tuples\nstruct S {\n  t: (\n");
        for i in 0..128 {
            let name = format!("x{}", "A".repeat(90));
            fields.push(format!("f{i}: ({name}: integer, y: boolean)"));
            expected.push_str(&format!(
                "    f{i}: (\n      {name}: integer,\n      y: boolean\n    ){}\n",
                if i == 127 { "" } else { "," }
            ));
        }
        expected.push_str("  ) // tuple detail\n}\n");
        let input = format!(
            "package p\n// nested tuples\nstruct S {{ t: ({}) // tuple detail\n}}\n",
            fields.join(", ")
        );
        for width in [100, 60, 40] {
            assert_width_format(
                &input,
                &expected,
                &FormatOptions {
                    max_line_length: Some(width),
                },
            );
        }
    }

    #[test]
    fn nested_tuples_break_outer_first_and_measure_again() {
        let input = "package p\nstruct S { pair: (inner: (a: A, b: B), tail: C) }\n";
        for (width, expected) in [
            (
                28,
                "package p\n\nstruct S {\n  pair: (\n    inner: (a: A, b: B),\n    tail: C\n  )\n}\n",
            ),
            (
                20,
                "package p\n\nstruct S {\n  pair: (\n    inner: (\n      a: A,\n      b: B\n    ),\n    tail: C\n  )\n}\n",
            ),
        ] {
            assert_width_format(
                input,
                expected,
                &FormatOptions {
                    max_line_length: Some(width),
                },
            );
        }
    }

    #[test]
    fn only_the_last_independent_tuple_breaks_when_that_is_enough() {
        assert_width_format(
            "package p\nstruct S { pairs: [(a: A, b: B): (c: C, d: D); 8] }\n",
            "package p\n\nstruct S {\n  pairs: [(a: A, b: B): (\n    c: C,\n    d: D\n  ); 8]\n}\n",
            &FormatOptions {
                max_line_length: Some(30),
            },
        );
    }

    #[test]
    fn a_trailing_comment_follows_the_broken_tuple_closer() {
        // A plain comment follows the closer, as before lint directives; a
        // directive stays on the first line, where the field starts.
        assert_width_format(
            "package p\nstruct S { pair: (a: A, b: B) // pair detail\n}\n",
            "package p\n\nstruct S {\n  pair: (\n    a: A,\n    b: B\n  ) // pair detail\n}\n",
            &FormatOptions {
                max_line_length: Some(19),
            },
        );
        assert_width_format(
            "package p\nstruct S {\n  pair: (a: A, b: B) // lint: allow x -- r\n}\n",
            "package p\n\nstruct S {\n  pair: ( // lint: allow x -- r\n    a: A,\n    b: B\n  )\n}\n",
            &FormatOptions {
                max_line_length: Some(19),
            },
        );
    }

    #[test]
    fn trailing_comments_do_not_cause_tuple_breaks() {
        let comment = "note".repeat(40);
        let input = format!("package p\nstruct S {{ pair: (a: A, b: B) // {comment}\n}}\n");
        let expected = format!("package p\n\nstruct S {{\n  pair: (a: A, b: B) // {comment}\n}}\n");
        assert_width_format(
            &input,
            &expected,
            &FormatOptions {
                max_line_length: Some(20),
            },
        );
    }

    #[test]
    fn unbreakable_strings_are_left_over_the_limit() {
        let value = "x".repeat(120);
        let input = format!("package p\nconst TEXT: string = \"{value}\"\n");
        let expected = format!("package p\n\nconst TEXT: string = \"{value}\"\n");
        assert_width_format(
            &input,
            &expected,
            &FormatOptions {
                max_line_length: Some(60),
            },
        );
    }

    #[test]
    fn no_width_limit_keeps_a_two_hundred_column_tuple_line() {
        let name = "A".repeat(181);
        let line = format!("  pair: (a: {name}, b: B)");
        assert_eq!(line.chars().count(), 200);
        let input = format!("package p\nstruct S {{\n{line}\n}}\n");
        let expected = format!("package p\n\nstruct S {{\n{line}\n}}\n");
        assert_width_format(
            &input,
            &expected,
            &FormatOptions {
                max_line_length: None,
            },
        );
    }

    #[test]
    fn width_one_breaks_every_tuple_and_keeps_the_tree() {
        assert_width_format(
            "package p\nstruct S { pair: (inner: (a: A, b: B), tail: C) }\n",
            "package p\n\nstruct S {\n  pair: (\n    inner: (\n      a: A,\n      b: B\n    ),\n    tail: C\n  )\n}\n",
            &FormatOptions {
                max_line_length: Some(1),
            },
        );
    }

    #[test]
    fn tuple_comments_keep_the_construct_verbatim_at_small_widths() {
        assert_width_format(
            "package p\nstruct S { pair: (a: A, /* note */ b: B) }\n",
            "package p\n\nstruct S {\n  pair: (a: A, /* note */ b: B)\n}\n",
            &FormatOptions {
                max_line_length: Some(1),
            },
        );
    }

    #[test]
    fn tuple_width_counts_unicode_scalars_in_the_initializer() {
        let input = "package p\nstruct S { pair: (a: A, b: B) = \"ééééé\" }\n";
        assert_width_format(
            input,
            "package p\n\nstruct S {\n  pair: (a: A, b: B) = \"ééééé\"\n}\n",
            &FormatOptions {
                max_line_length: Some(30),
            },
        );
        assert_width_format(
            input,
            "package p\n\nstruct S {\n  pair: (\n    a: A,\n    b: B\n  ) = \"ééééé\"\n}\n",
            &FormatOptions {
                max_line_length: Some(29),
            },
        );
    }

    #[test]
    fn a_broken_tuple_is_left_unformatted_at_every_width() {
        for width in [100, 60, 1] {
            assert!(matches!(
                format(
                    "package p\nstruct S { pair: (a: A }\n",
                    Profile::Typl,
                    &FormatOptions {
                        max_line_length: Some(width)
                    }
                ),
                FormatOutcome::ParseErrors(_)
            ));
        }
    }

    #[test]
    fn open_round_trips_in_modifier_order() {
        assert_width_format(
            "package p\ninternal   error open   enum E { A = 0 }\n",
            "package p\n\ninternal error open enum E {\n  A = 0\n}\n",
            &FormatOptions::default(),
        );
    }

    #[test]
    fn open_is_kept_on_a_derived_enumset() {
        assert_width_format(
            "package p\nopen enumset W : E\n",
            "package p\n\nopen enumset W: E\n",
            &FormatOptions::default(),
        );
    }
}
