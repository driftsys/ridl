//! Render checked model expressions. A bound has no domain until paired
//! with a run-time read, including when it names an untyped constant.

use super::{decimal, literal_tokens, operator, read_value};
use crate::{Ctx, ScalarBacking, ident, int_tokens};
use num_traits::ToPrimitive;
use proc_macro2::TokenStream;
use quote::quote;
use ridl_ir::codegen::v1::{self, ClauseExpr as Expr, ComparisonOp as Op, clause_expr::Kind};

type Translation<T> = Result<T, &'static str>;

#[derive(PartialEq, Eq, Clone, Copy)]
enum Domain {
    Integer,
    Float,
    Boolean,
    Enum(u32),
}

pub(super) struct Read {
    domain: Domain,
    tokens: TokenStream,
}

pub(super) struct Printer<'a> {
    pub ctx: &'a Ctx<'a>,
    pub params: &'a [v1::Param],
    pub reply: Option<&'a v1::TypeRef>,
    pub uses_args: bool,
    pub uses_reply: bool,
    /// The Rust expression of each run-time read, in order.
    pub reads: Vec<String>,
    /// True when a comparison was printed as `true` or `false`.
    pub folded: bool,
}

impl Printer<'_> {
    /// The Rust expression of a boolean node. `conjunction` is `true` when the
    /// result is an operand of `&&`, where an `||` needs parentheses.
    pub fn predicate(&mut self, node: &Expr, conjunction: bool) -> Translation<TokenStream> {
        match (node.kind(), node.token.as_str(), node.operands.as_slice()) {
            (Kind::Binary, op @ ("&&" | "||"), [a, b]) => {
                let and = op == "&&";
                let lhs = self.predicate(a, and)?;
                let rhs = self.predicate(b, and)?;
                Ok(if and {
                    quote!(#lhs && #rhs)
                } else if conjunction {
                    quote!((#lhs || #rhs))
                } else {
                    quote!(#lhs || #rhs)
                })
            }
            (Kind::Prefix, "!", [child]) => {
                let expr = self.predicate(child, false)?;
                Ok(quote!(::core::ops::Not::not(#expr)))
            }
            (Kind::Binary, op, [a, b]) => {
                let op = match op {
                    "<" => Op::Lt,
                    "<=" => Op::Le,
                    ">" => Op::Gt,
                    ">=" => Op::Ge,
                    "==" => Op::Eq,
                    "!=" => Op::Ne,
                    _ => return Err("arithmetic requires exact rational evaluation"),
                };
                let previous = (self.uses_args, self.uses_reply);
                let left = self.read(a)?;
                let right = self.read(b)?;
                match (left, right) {
                    (None, None) => Err("a comparison needs a run-time operand"),
                    (Some(x), None) => self.bound(x, op, b, previous),
                    (None, Some(y)) => self.bound(
                        y,
                        match op {
                            Op::Lt => Op::Gt,
                            Op::Le => Op::Ge,
                            Op::Gt => Op::Lt,
                            Op::Ge => Op::Le,
                            same => same,
                        },
                        a,
                        previous,
                    ),
                    (Some(x), Some(y)) => {
                        if x.domain != y.domain {
                            return Err("different run-time domains cannot be compared exactly");
                        }
                        if a.kind() == b.kind() && a.index == b.index {
                            return Err("an operand cannot be compared with itself");
                        }
                        let (x, y, op) = (x.tokens, y.tokens, operator(op as i32));
                        Ok(quote!(#x #op #y))
                    }
                }
            }
            _ => {
                let read = self
                    .read(node)?
                    .ok_or("a constant or literal alone is not a run-time boolean")?;
                if read.domain != Domain::Boolean {
                    return Err("expected a boolean operand");
                }
                Ok(read.tokens)
            }
        }
    }

    fn read(&mut self, node: &Expr) -> Translation<Option<Read>> {
        let read = self.read_node(node)?;
        self.reads
            .extend(read.iter().map(|read| read.tokens.to_string()));
        Ok(read)
    }

    fn read_node(&mut self, node: &Expr) -> Translation<Option<Read>> {
        let (binding, ty) = match node.kind() {
            Kind::Signal => return Err("a require clause cannot read a signal"),
            Kind::Parameter => {
                // Several parameters arrive in one argument struct. The
                // reason reaches a generated doc, which cites no issue.
                if self.params.iter().filter(|p| !is_stream(p)).count() > 1 {
                    return Err("the call has several non-stream parameters");
                }
                self.uses_args = true;
                let param = node
                    .index
                    .and_then(|i| self.params.get(i as usize))
                    .ok_or("absent parameter")?;
                (quote!(args), param.r#type.as_ref())
            }
            Kind::Result => {
                self.uses_reply = true;
                return self
                    .named(
                        quote!(reply),
                        true,
                        self.reply.ok_or("absent or tuple result")?,
                    )
                    .map(Some);
            }
            Kind::Field => {
                let [base] = node.operands.as_slice() else {
                    return Err("absent field base");
                };
                if base.kind() != Kind::Result {
                    return Err("only a result tuple field can be read");
                }
                self.uses_reply = true;
                let tuple = node
                    .tuple
                    .as_ref()
                    .and_then(|t| self.ctx.tuple(t.index))
                    .ok_or("absent result tuple")?;
                let field = node
                    .index
                    .and_then(|i| tuple.fields.get(i as usize))
                    .ok_or("absent result field")?;
                let name = ident(&field.name.as_ref().ok_or("absent field name")?.snake);
                (quote!(reply.#name), field.r#type.as_ref())
            }
            Kind::Literal | Kind::Constant | Kind::EnumMember => return Ok(None),
            Kind::Prefix
                if matches!(node.token.as_str(), "-" | "+")
                    && matches!(node.operands.as_slice(),[n] if n.kind()==Kind::Literal) =>
            {
                return Ok(None);
            }
            Kind::Binary | Kind::Prefix => {
                return Err("arithmetic or a compound comparison operand is unsupported");
            }
            _ => return Err("unsupported expression node"),
        };
        let ty = ty.ok_or("absent operand type")?;
        if ty.optional {
            return Err("optional operands are unsupported");
        }
        use v1::r#type::Kind as Type;
        let domain = match ty.kind.as_ref() {
            Some(Type::Named(reference)) => {
                return self
                    .named(binding, node.kind() == Kind::Parameter, reference)
                    .map(Some);
            }
            Some(Type::Primitive(p)) if node.kind() == Kind::Field => {
                match v1::PrimitiveType::try_from(*p) {
                    Ok(v1::PrimitiveType::Integer) => Domain::Integer,
                    Ok(v1::PrimitiveType::Float) => Domain::Float,
                    Ok(v1::PrimitiveType::Boolean) => Domain::Boolean,
                    _ => return Err("unsupported primitive field"),
                }
            }
            Some(Type::Stream(_)) => return Err("a stream parameter cannot be read"),
            _ => return Err("unsupported operand type"),
        };
        Ok(Some(Read {
            domain,
            tokens: binding,
        }))
    }

    pub(super) fn named(
        &self,
        binding: TokenStream,
        borrowed: bool,
        r: &v1::TypeRef,
    ) -> Translation<Read> {
        if r.reference == "ridl.std.Duration" {
            return Err("Duration is outside the supported domains");
        }
        if r.foreign && !borrowed {
            return Err("a tuple field type comes from another package");
        }
        let decl = self
            .ctx
            .target(r)
            .ok_or("absent declaration or another package that was not given to the backend")?;
        match decl.kind.as_ref() {
            Some(v1::declaration::Kind::Enum(_)) if !r.foreign => {
                let binding = if borrowed { quote!(*#binding) } else { binding };
                Ok(Read {
                    domain: Domain::Enum(r.index),
                    tokens: quote!(::core::primitive::i64::from(#binding)),
                })
            }
            Some(v1::declaration::Kind::Scalar(sc)) => {
                let domain = match sc.class() {
                    v1::ScalarClass::Integer => Domain::Integer,
                    v1::ScalarClass::Float => Domain::Float,
                    v1::ScalarClass::Boolean => Domain::Boolean,
                    _ => return Err("unsupported scalar backing"),
                };
                Ok(Read {
                    domain,
                    tokens: read_value(binding, r.foreign),
                })
            }
            _ if r.foreign => Err("only a scalar can come from another package"),
            _ => Err("expected a scalar or enum"),
        }
    }

    fn bound(
        &mut self,
        read: Read,
        op: Op,
        node: &Expr,
        previous: (bool, bool),
    ) -> Translation<TokenStream> {
        let value = match node.kind() {
            Kind::Literal => node.token.clone(),
            Kind::Prefix => format!("{}{}", node.token, node.operands[0].token),
            Kind::Constant => {
                let r = local_reference(node)?;
                if r.kind() != v1::DeclKind::Constant {
                    return Err("absent constant declaration");
                }
                let Some(v1::declaration::Kind::Constant(c)) =
                    self.ctx.declaration(r.index).and_then(|d| d.kind.as_ref())
                else {
                    return Err("absent constant");
                };
                c.value.clone()
            }
            Kind::EnumMember => {
                let base = node.operands.first().ok_or("absent enum type")?;
                let r = local_reference(base)?;
                if read.domain != Domain::Enum(r.index) {
                    return Err("different enum types");
                }
                let Some(v1::declaration::Kind::Enum(e)) =
                    self.ctx.local(r).and_then(|d| d.kind.as_ref())
                else {
                    return Err("absent enum");
                };
                node.index
                    .and_then(|i| e.values.get(i as usize))
                    .ok_or("absent enum member")?
                    .value
                    .to_string()
            }
            _ => return Err("unsupported comparison bound"),
        };
        let x = read.tokens;
        let mut op = op;
        let bound = match read.domain {
            Domain::Boolean => {
                let flag = value.parse::<bool>().map_err(|_| "invalid boolean bound")?;
                if !matches!(op, Op::Eq | Op::Ne) {
                    return Err("boolean ordering is unsupported");
                }
                return Ok(if flag == (op == Op::Eq) {
                    x
                } else {
                    quote!(!#x)
                });
            }
            Domain::Enum(_) | Domain::Integer => {
                let number = decimal(&value)
                    .filter(|n| n.is_integer())
                    .and_then(|n| n.to_integer().to_i64())
                    .ok_or("the bound is not an exact int64 value")?;
                // Fold only comparisons fixed by the Rust type. Restore
                // the bindings because the folded expression reads neither.
                let fixed = match (number, op) {
                    (i64::MAX, Op::Le) | (i64::MIN, Op::Ge) => Some(true),
                    (i64::MAX, Op::Gt) | (i64::MIN, Op::Lt) => Some(false),
                    _ => None,
                };
                if let Some(value) = fixed {
                    (self.uses_args, self.uses_reply) = previous;
                    self.folded = true;
                    return Ok(quote!(#value));
                }
                // Only the limit itself satisfies this one, and clippy
                // refuses the ordered form.
                if matches!((number, op), (i64::MAX, Op::Ge)) {
                    op = Op::Eq;
                }
                int_tokens(number)
            }
            Domain::Float => literal_tokens(&value, ScalarBacking::Float, op as i32)?,
        };
        let op = operator(op as i32);
        Ok(quote!(#x #op #bound))
    }
}

fn is_stream(param: &v1::Param) -> bool {
    matches!(
        param.r#type.as_ref().and_then(|ty| ty.kind.as_ref()),
        Some(v1::r#type::Kind::Stream(_))
    )
}

fn local_reference(node: &Expr) -> Translation<&v1::TypeRef> {
    let r = node.declaration.as_ref().ok_or("absent declaration")?;
    if r.foreign {
        return Err("a contract name comes from another package");
    }
    Ok(r)
}
