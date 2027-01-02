//! The contract-clause translator. It renders the clause forms it supports and
//! refuses every other form with a [`GenerateError`]: a dropped clause would
//! generate a provider that accepts arguments its own contract forbids.
//!
//! [`tree`] renders `Clause.tree`, the resolved expression tree. A model
//! written before the tree was added carries only `Clause.translation`, one
//! comparison of a subject with a numeric literal or the reason it was
//! refused, and this file renders that.
//!
//! Both read a scalar of this package as `args.0` or `reply.0`, and the tree
//! reads a scalar field of a tuple reply as `reply.<field>.0`. The newtype's
//! field is private, and the read is legal because the clause is emitted in a
//! descriptor `impl` block in the module that declares the type. A scalar of
//! another package is read through its public `get` accessor; its declaration
//! is in the model only when the caller handed the backend that package, as
//! `ridl build` does.
//!
//! Float bounds keep the exact rational comparisons of expr-core section 7:
//! `<=` and `>` use the largest binary64 value at or below the exact bound,
//! `>=` and `<` the smallest at or above it. An inexact `==` or `!=`, and a
//! bound beyond `f64::MAX` in magnitude, are refused.

mod tree;

use crate::{Ctx, GenerateError, ScalarBacking, class_backing, numeric_tokens};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::ToPrimitive;
use proc_macro2::TokenStream;
use quote::quote;
use ridl_ir::codegen::v1;
use std::cmp::Ordering;

/// Which clause kind a translation covers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClauseKind {
    Require,
    Ensure,
}

/// The translated body of one `require`/`ensure` method, and which of that
/// method's parameters the body reads — so the caller can name an unread
/// parameter `_args`/`_reply` and stay clippy-clean.
#[derive(Debug)]
pub(crate) struct ClauseBody {
    /// The method body expression: `Ok(())` when there is no clause of the
    /// kind, else `if <conjunction> { Ok(()) } else { Err(()) }`.
    pub expr: TokenStream,
    /// True when the body reads the `args` parameter.
    pub uses_args: bool,
    /// True when the body reads the `reply` parameter.
    pub uses_reply: bool,
    /// The attribute of the method, or nothing.
    ///
    /// Clippy refuses some predicates that compare one value several times: an
    /// operand written twice, two comparisons that it would write as one, and
    /// a predicate that is always true or always false. The body keeps every
    /// comparison of the contract, so a method rendered from trees allows those
    /// lints when it reads one value several times or holds a comparison that
    /// the Rust type decides.
    pub allow: TokenStream,
}

/// Renders every clause of `kind` on one interaction into a method body.
///
/// `params` is the interaction's declared parameters, including streams. A
/// parameter clause selects the single non-stream parameter by its declared
/// index. `reply` is the query's reply reference, present only for a query's
/// `ensure`, so `result` can be resolved and refused everywhere else.
pub(crate) fn translate(
    ctx: &Ctx,
    clauses: &[v1::Clause],
    kind: ClauseKind,
    params: &[v1::Param],
    reply: Option<&v1::TypeRef>,
) -> Result<ClauseBody, GenerateError> {
    let wanted = match kind {
        ClauseKind::Require => v1::ContractKind::Require,
        ClauseKind::Ensure => v1::ContractKind::Ensure,
    };

    let mut predicates: Vec<TokenStream> = Vec::new();
    let mut uses_args = false;
    let mut uses_reply = false;
    let mut reads: Vec<String> = Vec::new();
    let mut folded = false;

    let grouped = clauses
        .iter()
        .filter(|c| c.kind == wanted as i32)
        .nth(1)
        .is_some();
    for clause in clauses {
        if v1::ContractKind::try_from(clause.kind).ok() != Some(wanted) {
            continue;
        }
        if let Some(node) = &clause.tree {
            let mut printer = tree::Printer {
                ctx,
                params,
                reply,
                uses_args: false,
                uses_reply: false,
                reads: Vec::new(),
                folded: false,
            };
            predicates.push(
                printer
                    .predicate(node, grouped)
                    .map_err(|why| refuse(&clause.source, why))?,
            );
            uses_args |= printer.uses_args;
            uses_reply |= printer.uses_reply;
            reads.append(&mut printer.reads);
            folded |= printer.folded;
            continue;
        }
        let rendered = render_one(ctx, clause, params, reply)?;
        match rendered.subject {
            Subject::Arg => uses_args = true,
            Subject::Reply => uses_reply = true,
        }
        predicates.push(rendered.expr);
    }

    let expr = match predicates.into_iter().reduce(|a, b| quote! { #a && #b }) {
        None => quote! { ::core::result::Result::Ok(()) },
        Some(conjunction) => quote! {
            if #conjunction {
                ::core::result::Result::Ok(())
            } else {
                ::core::result::Result::Err(())
            }
        },
    };

    let count = reads.len();
    reads.sort_unstable();
    reads.dedup();
    let allow = if folded || reads.len() < count {
        quote! {
            #[allow(
                clippy::double_comparisons,
                clippy::eq_op,
                clippy::impossible_comparisons,
                clippy::nonminimal_bool,
                clippy::overly_complex_bool_expr,
                clippy::redundant_comparisons
            )]
        }
    } else {
        TokenStream::new()
    };

    Ok(ClauseBody {
        expr,
        uses_args,
        uses_reply,
        allow,
    })
}

/// Which method parameter a rendered clause reaches.
enum Subject {
    Arg,
    Reply,
}

struct Rendered {
    expr: TokenStream,
    subject: Subject,
}

/// The Rust operator of one accepted comparison.
fn operator(op: i32) -> TokenStream {
    match v1::ComparisonOp::try_from(op).unwrap_or(v1::ComparisonOp::Unspecified) {
        v1::ComparisonOp::Lt => quote! { < },
        v1::ComparisonOp::Le => quote! { <= },
        v1::ComparisonOp::Gt => quote! { > },
        v1::ComparisonOp::Ge => quote! { >= },
        v1::ComparisonOp::Eq => quote! { == },
        // `Unspecified` is unreachable from the lowering, which writes one of
        // the six it accepted. Kept total.
        v1::ComparisonOp::Ne | v1::ComparisonOp::Unspecified => quote! { != },
    }
}

fn render_one(
    ctx: &Ctx,
    clause: &v1::Clause,
    params: &[v1::Param],
    reply: Option<&v1::TypeRef>,
) -> Result<Rendered, GenerateError> {
    let source = clause.source.as_str();
    let comparison = match clause.translation.as_ref() {
        Some(v1::clause::Translation::Comparison(comparison)) => comparison,
        // The lowering states the reason it refused, and this printer prints
        // it: a refusal reaches the generated source as the note
        // `skipped_interface_note` writes.
        Some(v1::clause::Translation::Refused(reason)) => return Err(refuse(source, reason)),
        None => return Err(refuse(source, "no accepted comparison")),
    };

    match comparison.subject.as_ref() {
        Some(v1::comparison::Subject::Result(_)) => {
            let (backing, foreign) = reply
                .and_then(|reference| scalar_backing(ctx, reference))
                .ok_or_else(|| refuse(source, "`result` is not a named integer or float scalar"))?;
            let value = literal_tokens(&comparison.literal, backing, comparison.op)
                .map_err(|reason| refuse(source, reason))?;
            let op = operator(comparison.op);
            let read = read_value(quote! { reply }, foreign);
            Ok(Rendered {
                expr: quote! { #read #op #value },
                subject: Subject::Reply,
            })
        }
        Some(v1::comparison::Subject::Param(index)) => {
            let (backing, foreign) = params
                .get(*index as usize)
                .and_then(param_named_type)
                .and_then(|reference| scalar_backing(ctx, reference))
                .ok_or_else(|| {
                    refuse(
                        source,
                        "the parameter is not a named integer or float scalar",
                    )
                })?;
            let value = literal_tokens(&comparison.literal, backing, comparison.op)
                .map_err(|reason| refuse(source, reason))?;
            let op = operator(comparison.op);
            let read = read_value(quote! { args }, foreign);
            Ok(Rendered {
                expr: quote! { #read #op #value },
                subject: Subject::Arg,
            })
        }
        None => Err(refuse(source, "no accepted comparison")),
    }
}

/// Reads the clause literal exactly; `crates/ridl-ir/src/step.rs` holds the reader for step lattices.
fn decimal(text: &str) -> Option<BigRational> {
    let (mantissa, exponent) = text.split_once(['e', 'E']).unwrap_or((text, "0"));
    let exponent: i32 = exponent.parse().ok()?;
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let coefficient: BigInt = format!("{whole}{fraction}").parse().ok()?;
    let scale = i32::try_from(fraction.len()).ok()?.checked_sub(exponent)?;
    // Canonical source decimals are bounded by the source itself. Guard
    // exponent spellings supplied through IR against an excessive allocation.
    if exponent.unsigned_abs() > 10000 {
        return None;
    }
    let power = BigInt::from(10).pow(scale.unsigned_abs());
    Some(if scale >= 0 {
        BigRational::new(coefficient, power)
    } else {
        BigRational::from_integer(coefficient * power)
    })
}

/// Prints an integer unchanged, or a binary64 bound that preserves the exact
/// rational comparison. An exactly representable float literal is printed in
/// the shortest form that reads back as the same binary64 (`+0.5` becomes
/// `0.5` and `100` becomes `100.0`), so the output is always a Rust literal.
fn literal_tokens(
    value: &str,
    backing: ScalarBacking,
    op: i32,
) -> Result<TokenStream, &'static str> {
    match backing {
        ScalarBacking::Integer if !value.contains(['.', 'e', 'E']) => {
            Ok(numeric_tokens(value, false))
        }
        ScalarBacking::Float => {
            let exact = decimal(value).ok_or("the literal cannot be read as an exact decimal")?;
            let max = BigRational::from_float(f64::MAX).unwrap();
            if exact > max || exact < -max {
                return Err("the literal is outside the finite binary64 range");
            }
            // Start at the nearest binary64 value.
            // Only the exact rational comparison below decides its direction.
            let nearest = exact
                .to_f64()
                .ok_or("the literal cannot be converted to binary64")?;
            let represented = BigRational::from_float(nearest).unwrap();
            let ordering = represented.cmp(&exact);
            if ordering == Ordering::Equal {
                return Ok(numeric_tokens(&format!("{nearest:?}"), true));
            }
            let down = match v1::ComparisonOp::try_from(op) {
                Ok(v1::ComparisonOp::Le | v1::ComparisonOp::Gt) => true,
                Ok(v1::ComparisonOp::Ge | v1::ComparisonOp::Lt) => false,
                Ok(v1::ComparisonOp::Eq | v1::ComparisonOp::Ne) => {
                    return Err(
                        "the literal has no exact binary64 value, so `==` and `!=` cannot be checked exactly",
                    );
                }
                _ => return Err("no accepted comparison"),
            };
            let bound = match (down, ordering) {
                (true, Ordering::Greater) => nearest.next_down(),
                (false, Ordering::Less) => nearest.next_up(),
                _ => nearest,
            };
            Ok(numeric_tokens(&format!("{bound:?}"), true))
        }
        _ => Err("the literal does not match the subject's numeric type"),
    }
}

/// The backing of a named scalar, restricted to the integer and float classes
/// the accepted form allows. A scalar declared in another package is read from
/// the model's foreign declarations, the same resolution the codec uses.
///
/// The flag is `true` for a foreign scalar, whose newtype field is private to
/// the declaring module, so the clause reads it through the `get` accessor.
fn scalar_backing(ctx: &Ctx, reference: &v1::TypeRef) -> Option<(ScalarBacking, bool)> {
    let foreign = reference.foreign;
    let decl = if foreign {
        if !reference.resolved {
            return None;
        }
        ctx.model
            .foreign
            .get(reference.index as usize)?
            .declaration
            .as_ref()?
    } else {
        ctx.local(reference)?
    };
    let Some(v1::declaration::Kind::Scalar(sc)) = decl.kind.as_ref() else {
        return None;
    };
    match class_backing(sc.class) {
        backing @ (ScalarBacking::Integer | ScalarBacking::Float) => Some((backing, foreign)),
        _ => None,
    }
}

/// The expression that reads the scalar out of `binding`: the newtype field
/// for a scalar of this package, and the public accessor for a scalar of
/// another package.
fn read_value(binding: TokenStream, foreign: bool) -> TokenStream {
    if foreign {
        quote! { #binding.get() }
    } else {
        quote! { #binding.0 }
    }
}

fn param_named_type(param: &v1::Param) -> Option<&v1::TypeRef> {
    match param.r#type.as_ref()?.kind.as_ref()? {
        v1::r#type::Kind::Named(reference) => Some(reference),
        _ => None,
    }
}

/// The opening of every refusal this translator raises.
///
/// `skipped_interface_note` reads it to tell a clause gap from a call-shape
/// one, because the refusal that was actually raised is the only thing that
/// says which gap an interface was skipped for — reading the interface
/// instead reports the wrong owner when it has a call-shape gap on one
/// interaction and an untranslatable clause on another, which the corpus's
/// own `veh.cluster.VehicleStatus` does. Sharing the constant is what keeps a
/// rewording from reclassifying silently: change this and the note's match
/// changes with it.
pub(crate) const CLAUSE_REFUSAL: &str = "cannot translate contract clause";

pub(super) fn refuse(source: &str, reason: &str) -> GenerateError {
    GenerateError {
        message: format!("{CLAUSE_REFUSAL} `{source}`: {reason}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{ClauseKind, translate};
    use crate::Ctx;
    use ridl_ir::codegen::v1;
    use ridl_ir::v2;

    /// A package declaring one integer scalar, one float scalar and one
    /// interface whose single call carries the parameters and the clauses
    /// under test. The clause translation is a model fact, so
    /// a test states the source the lowering reads and reads the translation
    /// back out of the model.
    fn call_package(
        params: Vec<v2::Param>,
        contracts: Vec<v2::Contract>,
        reply: Option<&str>,
    ) -> v2::Package {
        let kind = match reply {
            Some(reply) => v2::decl::Kind::QueryDef(v2::QueryDef {
                params,
                return_type: Some(v2::ReturnType {
                    kind: Some(v2::return_type::Kind::Value(v2::FieldType {
                        optional: false,
                        kind: Some(v2::field_type::Kind::Named(reply.to_string())),
                    })),
                }),
                timing: None,
                contracts,
                family: ridl_ir::v2::Family::Dispatch as i32,
            }),
            None => v2::decl::Kind::CommandDef(v2::CommandDef {
                params,
                timing: None,
                contracts,
                family: ridl_ir::v2::Family::Dispatch as i32,
                shape: ridl_ir::v2::Shape::None as i32,
            }),
        };
        v2::Package {
            name: "p".to_string(),
            decls: vec![
                scalar_decl("Level", v2::PrimitiveType::Integer),
                scalar_decl("Rate", v2::PrimitiveType::Float),
            ],
            interfaces: vec![v2::Interface {
                name: "Iface".to_string(),
                visibility: v2::Visibility::Public as i32,
                doc: String::new(),
                labels: Vec::new(),
                deprecated: None,
                number: 1,
                provisional: false,
                interactions: vec![v2::Decl {
                    limit: None,
                    name: "call".to_string(),
                    visibility: v2::Visibility::Public as i32,
                    is_error: false,
                    doc: String::new(),
                    labels: Vec::new(),
                    deprecated: None,
                    ordinal: 1,
                    kind: Some(kind),
                    links: Vec::new(),
                    see: Vec::new(),
                    since: Vec::new(),
                }],
                links: Vec::new(),
                see: Vec::new(),
                since: Vec::new(),
            }],
            services: Vec::new(),
            retired: Vec::new(),
            unit: String::new(),
        }
    }

    /// The lowered parameters, clauses and reply reference of the one call.
    fn shape_of(model: &v1::Model) -> (&[v1::Param], &[v1::Clause], Option<&v1::TypeRef>) {
        let slot = &model.interfaces[0].slots[0];
        let Some(v1::interaction_slot::Occupant::Interaction(interaction)) = slot.occupant.as_ref()
        else {
            panic!("the lowered interface carries no interaction");
        };
        match interaction.shape.as_ref() {
            Some(v1::interaction::Shape::Command(command)) => {
                (&command.params, &command.clauses, None)
            }
            Some(v1::interaction::Shape::Query(query)) => (
                &query.params,
                &query.clauses,
                query
                    .reply_payload
                    .as_ref()
                    .and_then(|payload| payload.r#type.as_ref()),
            ),
            _ => panic!("the lowered interaction is neither a command nor a query"),
        }
    }

    fn scalar_decl(name: &str, prim: v2::PrimitiveType) -> v2::Decl {
        v2::Decl {
            limit: None,
            name: name.to_string(),
            visibility: v2::Visibility::Public as i32,
            is_error: false,
            doc: String::new(),
            labels: Vec::new(),
            deprecated: None,
            ordinal: 0,
            kind: Some(v2::decl::Kind::TypeDef(v2::TypeDef {
                backing: Some(v2::Backing {
                    kind: Some(v2::backing::Kind::Primitive(prim as i32)),
                }),
                constraint: None,
                declared_init: None,
                init: None,
                width: None,
            })),
            links: Vec::new(),
            see: Vec::new(),
            since: Vec::new(),
        }
    }

    fn param(name: &str, type_ref: &str) -> v2::Param {
        v2::Param {
            name: name.to_string(),
            r#type: Some(v2::FieldType {
                optional: false,
                kind: Some(v2::field_type::Kind::Named(type_ref.to_string())),
            }),
            doc: String::new(),
            links: Vec::new(),
            see: Vec::new(),
            since: Vec::new(),
        }
    }

    fn clause(kind: v2::ContractKind, source: &str) -> v2::Contract {
        v2::Contract {
            kind: kind as i32,
            source: source.to_string(),
            signal_refs: Vec::new(),
            param_refs: Vec::new(),
            uses_result: false,
            tree: None,
            observer_id: String::new(),
        }
    }

    fn dense(tokens: &proc_macro2::TokenStream) -> String {
        tokens
            .to_string()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect()
    }

    #[test]
    fn an_accepted_parameter_clause_reaches_the_newtype_field() {
        let package = call_package(
            vec![param("level", "Level")],
            vec![clause(v2::ContractKind::Require, "level < 100")],
            None,
        );
        let model = ridl_ir::codegen::lower(&package, &[]);
        let ctx = Ctx::new(&package, &model);
        let (params, clauses, reply) = shape_of(&model);

        let body = translate(&ctx, clauses, ClauseKind::Require, params, reply).expect("accepted");
        assert!(body.uses_args);
        assert!(!body.uses_reply);
        assert_eq!(
            dense(&body.expr),
            "ifargs.0<100{::core::result::Result::Ok(())}else{::core::result::Result::Err(())}"
        );
    }

    /// A clause on a parameter whose scalar is declared in another package
    /// reads the value through the public accessor, because the newtype field
    /// is private to the declaring module.
    #[test]
    fn a_parameter_clause_on_a_foreign_scalar_is_accepted() {
        let mut foreign = call_package(Vec::new(), Vec::new(), None);
        foreign.name = "q".to_string();
        foreign.interfaces.clear();
        let package = call_package(
            vec![param("level", "q.Level")],
            vec![clause(v2::ContractKind::Require, "level < 100")],
            None,
        );
        let model = ridl_ir::codegen::lower(&package, &[&foreign]);
        let ctx = Ctx::new(&package, &model);
        let (params, clauses, reply) = shape_of(&model);

        let body = translate(&ctx, clauses, ClauseKind::Require, params, reply)
            .expect("a foreign integer scalar is accepted");
        assert_eq!(
            dense(&body.expr),
            "ifargs.get()<100{::core::result::Result::Ok(())}else{::core::result::Result::Err(())}"
        );
    }

    /// A tree reads a scalar of another package only as a parameter or a
    /// result, not as a tuple field. An enum of another package is refused in
    /// both positions.
    #[test]
    fn a_tree_reads_only_a_borrowed_scalar_of_another_package() {
        let mut foreign = call_package(Vec::new(), Vec::new(), None);
        foreign.name = "q".to_string();
        foreign.interfaces.clear();
        let mut mode = scalar_decl("Mode", v2::PrimitiveType::Integer);
        mode.kind = Some(v2::decl::Kind::EnumDef(v2::EnumDef {
            values: vec![v2::EnumValue {
                name: "LOW".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        }));
        foreign.decls.push(mode);
        let package = call_package(vec![param("level", "q.Level")], Vec::new(), Some("q.Mode"));
        let model = ridl_ir::codegen::lower(&package, &[&foreign]);
        let ctx = Ctx::new(&package, &model);
        let (params, _, reply) = shape_of(&model);
        let printer = super::tree::Printer {
            ctx: &ctx,
            params,
            reply,
            uses_args: false,
            uses_reply: false,
            reads: Vec::new(),
            folded: false,
        };
        let level = super::param_named_type(&params[0]).unwrap();
        let read =
            |reference, borrowed| printer.named(quote::quote! { value }, borrowed, reference);
        assert!(read(level, true).is_ok());
        assert_eq!(
            read(level, false).err(),
            Some("a tuple field type comes from another package")
        );
        for borrowed in [true, false] {
            assert!(read(reply.unwrap(), borrowed).is_err());
        }
    }

    /// An `ensure` clause on a reply whose scalar is declared in another
    /// package reads the value through the public accessor.
    #[test]
    fn a_result_clause_on_a_foreign_scalar_is_accepted() {
        let mut foreign = call_package(Vec::new(), Vec::new(), None);
        foreign.name = "q".to_string();
        foreign.interfaces.clear();
        let package = call_package(
            Vec::new(),
            vec![clause(v2::ContractKind::Ensure, "result < 100")],
            Some("q.Level"),
        );
        let model = ridl_ir::codegen::lower(&package, &[&foreign]);
        let ctx = Ctx::new(&package, &model);
        let (params, clauses, reply) = shape_of(&model);

        let body = translate(&ctx, clauses, ClauseKind::Ensure, params, reply)
            .expect("a foreign integer reply scalar is accepted");
        assert_eq!(
            dense(&body.expr),
            "ifreply.get()<100{::core::result::Result::Ok(())}else{::core::result::Result::Err(())}"
        );
    }

    /// An `ensure` clause on a reply whose float scalar is declared in another
    /// package reads the value through the public accessor with the float
    /// literal. The parameter names a second foreign scalar, an integer, that
    /// the lowering lists first, so a lookup at the wrong foreign index reads
    /// the wrong class.
    #[test]
    fn a_result_clause_on_a_foreign_float_scalar_is_accepted() {
        let mut foreign = call_package(Vec::new(), Vec::new(), None);
        foreign.name = "q".to_string();
        foreign.interfaces.clear();
        let package = call_package(
            vec![param("level", "q.Level")],
            vec![clause(v2::ContractKind::Ensure, "result <= 0.5")],
            Some("q.Rate"),
        );
        let model = ridl_ir::codegen::lower(&package, &[&foreign]);
        let ctx = Ctx::new(&package, &model);
        let (params, clauses, reply) = shape_of(&model);

        let body = translate(&ctx, clauses, ClauseKind::Ensure, params, reply)
            .expect("a foreign float reply scalar is accepted");
        assert_eq!(
            dense(&body.expr),
            "ifreply.get()<=0.5{::core::result::Result::Ok(())}else{::core::result::Result::Err(())}"
        );
    }

    /// A clause on a scalar of a package the backend was not given is refused
    /// with that cause, not as a subject that is not a numeric scalar.
    #[test]
    fn a_clause_on_a_scalar_of_a_package_not_given_names_the_cause() {
        let package = call_package(
            vec![param("level", "q.Level")],
            vec![clause(v2::ContractKind::Require, "level < 100")],
            None,
        );
        let model = ridl_ir::codegen::lower(&package, &[]);
        let ctx = Ctx::new(&package, &model);
        let (params, clauses, reply) = shape_of(&model);

        let error = translate(&ctx, clauses, ClauseKind::Require, params, reply)
            .expect_err("the clause is refused");
        assert!(
            error
                .message
                .ends_with("declared in another package that was not given to the backend"),
            "{}",
            error.message
        );
    }

    /// Pins `Comparison::Le`'s emitted operator: `<=`, not `<` or any other
    /// token. Before this test, `<=` appeared in no test and no fixture, so a
    /// mutation emitting `<` for `Comparison::Le` passed the whole suite.
    #[test]
    fn a_le_comparison_emits_the_le_operator() {
        let package = call_package(
            vec![param("level", "Level")],
            vec![clause(v2::ContractKind::Require, "level <= 100")],
            None,
        );
        let model = ridl_ir::codegen::lower(&package, &[]);
        let ctx = Ctx::new(&package, &model);
        let (params, clauses, reply) = shape_of(&model);

        let body = translate(&ctx, clauses, ClauseKind::Require, params, reply).expect("accepted");
        assert_eq!(
            dense(&body.expr),
            "ifargs.0<=100{::core::result::Result::Ok(())}else{::core::result::Result::Err(())}"
        );
    }

    /// Pins `Comparison::Eq`'s emitted operator: `==`, not `!=` or any other
    /// token. Before this test, `==` appeared in no test and no fixture, so a
    /// mutation swapping `Comparison::Eq` and `Comparison::Ne` passed the whole
    /// suite.
    #[test]
    fn an_eq_comparison_emits_the_eq_operator() {
        let package = call_package(
            vec![param("level", "Level")],
            vec![clause(v2::ContractKind::Require, "level == 100")],
            None,
        );
        let model = ridl_ir::codegen::lower(&package, &[]);
        let ctx = Ctx::new(&package, &model);
        let (params, clauses, reply) = shape_of(&model);

        let body = translate(&ctx, clauses, ClauseKind::Require, params, reply).expect("accepted");
        assert_eq!(
            dense(&body.expr),
            "ifargs.0==100{::core::result::Result::Ok(())}else{::core::result::Result::Err(())}"
        );
    }

    /// Pins `Comparison::Ne`'s emitted operator: `!=`, not `==` or any other
    /// token. Before this test, `!=` appeared in no test and no fixture, so a
    /// mutation swapping `Comparison::Eq` and `Comparison::Ne` passed the whole
    /// suite.
    #[test]
    fn a_ne_comparison_emits_the_ne_operator() {
        let package = call_package(
            vec![param("level", "Level")],
            vec![clause(v2::ContractKind::Require, "level != 100")],
            None,
        );
        let model = ridl_ir::codegen::lower(&package, &[]);
        let ctx = Ctx::new(&package, &model);
        let (params, clauses, reply) = shape_of(&model);

        let body = translate(&ctx, clauses, ClauseKind::Require, params, reply).expect("accepted");
        assert_eq!(
            dense(&body.expr),
            "ifargs.0!=100{::core::result::Result::Ok(())}else{::core::result::Result::Err(())}"
        );
    }

    #[test]
    fn a_float_backed_result_clause_emits_a_float_literal() {
        let package = call_package(
            vec![param("window", "Level")],
            vec![clause(v2::ContractKind::Ensure, "result >= 0")],
            Some("Rate"),
        );
        let model = ridl_ir::codegen::lower(&package, &[]);
        let ctx = Ctx::new(&package, &model);
        let (params, clauses, reply) = shape_of(&model);

        let body = translate(&ctx, clauses, ClauseKind::Ensure, params, reply).expect("accepted");
        assert!(body.uses_reply);
        assert!(!body.uses_args);
        // Rate is float-backed, so the literal is a float.
        assert_eq!(
            dense(&body.expr),
            "ifreply.0>=0.0{::core::result::Result::Ok(())}else{::core::result::Result::Err(())}"
        );
    }

    #[test]
    fn several_clauses_of_one_kind_are_conjoined() {
        let package = call_package(
            vec![param("level", "Level")],
            vec![
                clause(v2::ContractKind::Require, "level < 100"),
                clause(v2::ContractKind::Require, "level >= 0"),
            ],
            None,
        );
        let model = ridl_ir::codegen::lower(&package, &[]);
        let ctx = Ctx::new(&package, &model);
        let (params, clauses, reply) = shape_of(&model);

        let body = translate(&ctx, clauses, ClauseKind::Require, params, reply).expect("accepted");
        assert_eq!(
            dense(&body.expr),
            "ifargs.0<100&&args.0>=0{::core::result::Result::Ok(())}else{::core::result::Result::Err(())}"
        );
    }

    #[test]
    fn no_clause_of_a_kind_emits_ok() {
        let package = call_package(
            vec![param("level", "Level")],
            vec![clause(v2::ContractKind::Require, "level < 100")],
            Some("Level"),
        );
        let model = ridl_ir::codegen::lower(&package, &[]);
        let ctx = Ctx::new(&package, &model);
        let (params, clauses, reply) = shape_of(&model);

        // No ensure clause present.
        let body = translate(&ctx, clauses, ClauseKind::Ensure, params, reply).expect("empty");
        assert!(!body.uses_args);
        assert!(!body.uses_reply);
        assert_eq!(dense(&body.expr), "::core::result::Result::Ok(())");
    }

    #[test]
    fn a_compound_clause_is_refused() {
        let package = call_package(
            vec![param("level", "Level")],
            vec![clause(
                v2::ContractKind::Require,
                "level < 100 || level == 0",
            )],
            None,
        );
        let model = ridl_ir::codegen::lower(&package, &[]);
        let ctx = Ctx::new(&package, &model);
        let (params, clauses, reply) = shape_of(&model);

        let error =
            translate(&ctx, clauses, ClauseKind::Require, params, reply).expect_err("refused");
        assert!(error.message.contains("cannot translate contract clause"));
    }

    #[test]
    fn a_unit_literal_is_refused() {
        let package = call_package(
            vec![param("window", "Level")],
            vec![clause(v2::ContractKind::Require, "window > 0ms")],
            None,
        );
        let model = ridl_ir::codegen::lower(&package, &[]);
        let ctx = Ctx::new(&package, &model);
        let (params, clauses, reply) = shape_of(&model);

        translate(&ctx, clauses, ClauseKind::Require, params, reply).expect_err("refused");
    }

    #[test]
    fn a_result_subject_outside_an_ensure_is_refused() {
        let package = call_package(
            vec![param("level", "Level")],
            // `result` with no reply type in scope (a require clause) is
            // refused.
            vec![clause(v2::ContractKind::Require, "result >= 0")],
            None,
        );
        let model = ridl_ir::codegen::lower(&package, &[]);
        let ctx = Ctx::new(&package, &model);
        let (params, clauses, reply) = shape_of(&model);

        translate(&ctx, clauses, ClauseKind::Require, params, reply).expect_err("refused");
    }

    #[test]
    fn a_fractional_literal_on_an_integer_subject_is_refused() {
        let package = call_package(
            vec![param("level", "Level")],
            vec![clause(v2::ContractKind::Require, "level < 1.5")],
            None,
        );
        let model = ridl_ir::codegen::lower(&package, &[]);
        let ctx = Ctx::new(&package, &model);
        let (params, clauses, reply) = shape_of(&model);

        translate(&ctx, clauses, ClauseKind::Require, params, reply).expect_err("refused");
    }

    fn float_clause(source: &str, ensure: bool) -> Result<String, crate::GenerateError> {
        let kind = if ensure {
            v2::ContractKind::Ensure
        } else {
            v2::ContractKind::Require
        };
        let package = call_package(
            vec![param("rate", "Rate")],
            vec![clause(kind, source)],
            ensure.then_some("Rate"),
        );
        let model = ridl_ir::codegen::lower(&package, &[]);
        let ctx = Ctx::new(&package, &model);
        let (params, clauses, reply) = shape_of(&model);
        translate(
            &ctx,
            clauses,
            if ensure {
                ClauseKind::Ensure
            } else {
                ClauseKind::Require
            },
            params,
            reply,
        )
        .map(|body| {
            syn::parse2::<syn::Expr>(body.expr.clone()).expect("valid Rust expression tokens");
            dense(&body.expr)
        })
    }

    #[test]
    fn float_inequalities_round_in_the_refusing_direction() {
        // Unrounded literals and swapped up/down bounds change these outputs.
        for (literal, down, up) in [
            ("0.1", "0.09999999999999999", "0.1"),
            ("1e-1", "0.09999999999999999", "0.1"),
            ("1E-1", "0.09999999999999999", "0.1"),
            ("-0.1", "-0.1", "-0.09999999999999999"),
            ("1e-324", "0.0", "5e-324"),
            ("-1e-324", "-5e-324", "-0.0"),
        ] {
            for (op, bound) in [("<=", down), (">", down), (">=", up), ("<", up)] {
                for (subject, field, ensure) in [("rate", "args", false), ("result", "reply", true)]
                {
                    let source = format!("{subject} {op} {literal}");
                    assert_eq!(
                        float_clause(&source, ensure).map_err(|error| error.message),
                        Ok(format!(
                            "if{field}.0{op}{bound}{{::core::result::Result::Ok(())}}else{{::core::result::Result::Err(())}}"
                        )),
                        "{source}"
                    );
                }
            }
        }
    }

    #[test]
    fn exact_float_literals_are_printed_as_rust_float_literals() {
        // A spelling the lowering accepts is not always a Rust literal: `+0.5`
        // and `.5` are not, and `1.e3` is not either. Each exact literal is
        // printed in the shortest form that reads back as the same binary64;
        // zero has no sign there, and every comparison treats the two zeros alike.
        for (literal, expected) in [
            ("0.5", "0.5"),
            ("+0.5", "0.5"),
            (".5", "0.5"),
            ("-.5", "-0.5"),
            ("+.5", "0.5"),
            ("5.", "5.0"),
            ("-5.", "-5.0"),
            ("+5", "5.0"),
            ("1.e3", "1000.0"),
            ("1.50", "1.5"),
            ("100.0", "100.0"),
            ("100", "100.0"),
            ("100e0", "100.0"),
            ("1e2", "100.0"),
            ("1e22", "1e22"),
            ("0.0000152587890625", "1.52587890625e-5"),
            ("1E+2", "100.0"),
            ("-0.0", "0.0"),
            ("-0.5", "-0.5"),
        ] {
            for op in ["<=", ">", ">=", "<", "==", "!="] {
                assert_eq!(
                    float_clause(&format!("rate {op} {literal}"), false).expect("exact"),
                    format!(
                        "ifargs.0{op}{expected}{{::core::result::Result::Ok(())}}else{{::core::result::Result::Err(())}}"
                    ),
                    "rate {op} {literal}"
                );
            }
        }
    }

    #[test]
    fn an_integer_guard_in_the_printer_refuses_a_float_spelling() {
        // The lowering refuses these first, so only a direct call reaches the guard.
        for literal in ["1.5", "1e2", "1E2", "5."] {
            assert_eq!(
                super::literal_tokens(literal, crate::ScalarBacking::Integer, 1)
                    .err()
                    .map(str::to_string),
                Some("the literal does not match the subject's numeric type".to_string()),
                "{literal}"
            );
        }
        assert!(super::literal_tokens("12", crate::ScalarBacking::Integer, 1).is_ok());
    }

    #[test]
    fn the_exponent_limit_is_judged_on_the_exponent_not_on_the_scale() {
        // `0.1e10001` has scale -10000 but exponent 10001; the second literal has
        // exponent -10000 and scale 10011.
        assert_eq!(
            float_clause("rate <= 0.1e10001", false).map_err(|error| error.message),
            Err(
                "cannot translate contract clause `rate <= 0.1e10001`: the literal cannot be read as an exact decimal"
                    .to_string()
            )
        );
        assert_eq!(
            float_clause("rate <= 0.00000000001e-10000", false).map_err(|error| error.message),
            Ok("ifargs.0<=0.0{::core::result::Result::Ok(())}else{::core::result::Result::Err(())}"
                .to_string())
        );
    }

    #[test]
    fn the_exponent_limit_holds_for_every_sign_and_comparison() {
        for (literal, down, up) in [
            ("-1e-10000", "-5e-324", "-0.0"),
            ("1.5e-10000", "0.0", "5e-324"),
        ] {
            for (op, bound) in [("<=", down), (">", down), (">=", up), ("<", up)] {
                assert_eq!(
                    float_clause(&format!("rate {op} {literal}"), false)
                        .map_err(|error| error.message),
                    Ok(format!(
                        "ifargs.0{op}{bound}{{::core::result::Result::Ok(())}}else{{::core::result::Result::Err(())}}"
                    )),
                    "rate {op} {literal}"
                );
            }
        }
    }

    #[test]
    fn exact_binary64_range_boundary() {
        let max_text = format!("{:.0}", f64::MAX);
        let max = num_bigint::BigInt::parse_bytes(max_text.as_bytes(), 10).unwrap();
        assert_eq!(
            num_rational::BigRational::from_integer(max.clone()),
            num_rational::BigRational::from_float(f64::MAX).unwrap()
        );
        for sign in ["", "-"] {
            for op in ["<=", ">", ">=", "<", "==", "!="] {
                let text = float_clause(&format!("rate {op} {sign}{max_text}"), false).unwrap();
                assert_eq!(
                    text,
                    format!(
                        "ifargs.0{op}{sign}1.7976931348623157e308{{::core::result::Result::Ok(())}}else{{::core::result::Result::Err(())}}"
                    )
                );
                assert!(
                    !text.contains("is_finite") && !text.contains("is_infinite"),
                    "{text}"
                );
                for offset in [
                    num_bigint::BigInt::from(1),
                    num_bigint::BigInt::from(10).pow(291),
                    (num_bigint::BigInt::from(1) << 970usize) - num_bigint::BigInt::from(1),
                    (num_bigint::BigInt::from(1) << 970usize) + num_bigint::BigInt::from(1),
                ] {
                    let literal = format!("{sign}{}", &max + offset);
                    let error = float_clause(&format!("rate {op} {literal}"), false)
                        .expect_err("an exact value beyond the limit must be refused");
                    assert!(
                        error
                            .message
                            .ends_with("the literal is outside the finite binary64 range"),
                        "{error:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn ir_float_literals_outside_finite_binary64_range_are_refused() {
        for op in [">", "<=", "<", ">=", "==", "!="] {
            for literal in ["1e999", "-1e999", "1e10000", "-1.5e10000", "15e9999"] {
                for (subject, ensure) in [("rate", false), ("result", true)] {
                    let error = float_clause(&format!("{subject} {op} {literal}"), ensure)
                        .expect_err("an out-of-range IR literal must not be clamped");
                    assert!(
                        error.message.contains("outside the finite binary64 range"),
                        "{error:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn inexact_float_equality_is_refused() {
        for op in ["==", "!="] {
            for subject in ["rate", "result"] {
                let error = float_clause(&format!("{subject} {op} 0.1"), subject == "result")
                    .expect_err("no binary64 value equals the exact tenth");
                assert!(error.message.contains("cannot translate contract clause"));
                assert!(
                    error.message.contains("no exact binary64 value"),
                    "{error:?}"
                );
            }
        }
    }

    #[test]
    fn negative_float_exponent_at_the_magnitude_limit_has_a_finite_lower_bound() {
        assert_eq!(
            float_clause("rate <= 1e-10000", false).map_err(|error| error.message),
            Ok("ifargs.0<=0.0{::core::result::Result::Ok(())}else{::core::result::Result::Err(())}".to_string())
        );
    }

    #[test]
    fn out_of_range_float_literals_and_unreadable_exponents_are_refused() {
        // Each refusal must retain its cause; a common prefix cannot distinguish them.
        for (expression, reason) in [
            (
                "== 0.1",
                "the literal has no exact binary64 value, so `==` and `!=` cannot be checked exactly",
            ),
            (
                "!= 0.1",
                "the literal has no exact binary64 value, so `==` and `!=` cannot be checked exactly",
            ),
            (
                ">= 1e999",
                "the literal is outside the finite binary64 range",
            ),
            (
                "< 1e999",
                "the literal is outside the finite binary64 range",
            ),
            (
                "<= -1e999",
                "the literal is outside the finite binary64 range",
            ),
            (
                "> -1e999",
                "the literal is outside the finite binary64 range",
            ),
            (
                "<= 1e10001",
                "the literal cannot be read as an exact decimal",
            ),
            (
                "<= 1e-10001",
                "the literal cannot be read as an exact decimal",
            ),
            (
                "<= 1e2147483648",
                "the literal cannot be read as an exact decimal",
            ),
        ] {
            let source = format!("rate {expression}");
            assert_eq!(
                float_clause(&source, false).map_err(|error| error.message),
                Err(format!(
                    "cannot translate contract clause `{source}`: {reason}"
                ))
            );
        }
    }
}
