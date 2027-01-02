//! Which changes of a comparison concern one interface, for the history of
//! its hash (ADR-0014 decision 15).

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use ridl_ir::catalog_hash::{InterfaceHasher, InterfaceReach};
use ridl_ir::v2::{InterfaceShape, Package, members_of_unit, unit_retired};

use crate::unit_verdict::{OneSided, history_verdict, uncertain_contracts};
use crate::{Category, Change, Verdict};

/// An interface of the new side, with the compared interface that held its
/// number in the same unit on the old side. The number is the identity: a rename, or a
/// move to another package of the unit, leaves one interface. An inline
/// service shape is an interface here; an instance of a nested member is not.
pub struct ComparedInterface<'a> {
    unit: &'a str,
    old_packages: &'a [&'a Package],
    new_packages: &'a [&'a Package],
    /// The interface number.
    pub number: u32,
    /// The catalog name on the new side.
    pub name: String,
    /// The interface hash on the new side.
    pub hash: [u8; 32],
    /// The interface hash on the old side. `None` when no single interface
    /// held the number there, when the number was retired there, or when the
    /// unit was not compared.
    pub old_hash: Option<[u8; 32]>,
    old: Option<InterfaceReach<'a>>,
    new: InterfaceReach<'a>,
    known: Rc<Known<'a>>,
}

/// Every name that a change path can hold, on either side of the comparison.
struct Known<'a> {
    packages: BTreeSet<&'a str>,
    /// Each declaration, interface and service, with its package.
    declared: BTreeSet<(&'a str, &'a str)>,
}

impl<'a> Known<'a> {
    fn new(packages: impl Iterator<Item = &'a Package>) -> Self {
        let mut known = Self {
            packages: BTreeSet::new(),
            declared: BTreeSet::new(),
        };
        for package in packages {
            let home = package.name.as_str();
            known.packages.insert(home);
            let decls = package.decls.iter().map(|decl| decl.name.as_str());
            let services = package.services.iter().map(|service| service.name.as_str());
            let shapes = package.shapes().map(|shape| shape.name);
            let names = decls.chain(services).chain(shapes);
            known.declared.extend(names.map(|name| (home, name)));
        }
        known
    }
}

/// Pairs the interfaces of `unit` by number. `old` and `new` are the complete
/// scopes that the catalog hash of each side reads, remote packages included.
/// `compared` holds the old packages whose interfaces the changes cover. Only
/// these give an old interface: nothing was compared with an interface of a
/// remote package, so its hash must not start a history.
/// The result is in number order. An interface without a number (0) is left
/// out, and so are interfaces that share one number on the new side.
pub fn compare_interfaces<'a>(
    unit: &'a str,
    compared: &[&'a Package],
    old: &'a [&'a Package],
    new: &'a [&'a Package],
) -> Vec<ComparedInterface<'a>> {
    let old_hasher = InterfaceHasher::new(unit, old);
    let new_hasher = InterfaceHasher::new(unit, new);
    let known = Rc::new(Known::new(old.iter().chain(new).copied()));
    let mut old_shapes = shapes_by_number(unit, compared);
    for entry in unit_retired(unit, compared) {
        old_shapes.remove(&entry.number);
    }
    shapes_by_number(unit, new)
        .into_iter()
        .map(|(number, (package, shape))| {
            let before = old_shapes.get(&number);
            ComparedInterface {
                unit,
                old_packages: old,
                new_packages: new,
                number,
                name: package.catalog_name(&shape),
                hash: new_hasher.hash(package, &shape),
                old_hash: before.map(|(package, shape)| old_hasher.hash(package, shape)),
                old: before.map(|(package, shape)| old_hasher.reach(package, shape)),
                new: new_hasher.reach(package, &shape),
                known: known.clone(),
            }
        })
        .collect()
}

/// The shapes of `unit` whose number no other shape of the unit has.
fn shapes_by_number<'a>(
    unit: &str,
    packages: &[&'a Package],
) -> BTreeMap<u32, (&'a Package, InterfaceShape<'a>)> {
    let mut read = BTreeSet::new();
    let mut shared = BTreeSet::from([0]);
    let mut shapes = BTreeMap::new();
    // A package named twice is read once, as the hash reads it.
    for package in members_of_unit(unit, packages).filter(|p| read.insert(p.name.as_str())) {
        for shape in package.shapes() {
            let number = shape.interface.number;
            if shapes.insert(number, (package, shape)).is_some() {
                shared.insert(number);
            }
        }
    }
    shapes.retain(|number, _| !shared.contains(number));
    shapes
}

impl ComparedInterface<'_> {
    /// Whether `change` concerns this interface, on the old or on the new side:
    ///
    /// - its declaration is the interface, the service that holds the inline
    ///   shape, an interface nested in it at any depth, or a declaration that
    ///   one of these reaches, in any package;
    /// - it has no declaration, and its package holds one of those;
    /// - neither side has the declaration, or the package, that its path names.
    ///   Such a change cannot be attributed, so it concerns every interface:
    ///   in a verdict, and also as a change that explains a moved hash, unless
    ///   it is one of documentation or of the provisional flag.
    pub fn concerned_by(&self, change: &Change) -> bool {
        let package = change.package();
        match change.declaration() {
            Some(name) => {
                self.holds(package, name) || !self.known.declared.contains(&(package, name))
            }
            None => self.reads(package) || !self.known.packages.contains(package),
        }
    }

    /// The worst verdict of the changes that concern this interface.
    pub fn verdict(&self, changes: &[Change]) -> Verdict {
        self.worst(changes, |change| change.verdict)
    }

    /// The verdict for carrying the earlier hashes past a changed hash: as
    /// [`UnitVerdicts::history_verdict`](crate::UnitVerdicts::history_verdict)
    /// for the changes and the clauses of this interface.
    pub fn history_verdict(&self, changes: &[Change]) -> Verdict {
        if self.uncertain_contracts() {
            return Verdict::Breaking;
        }
        self.worst(changes, history_verdict)
    }

    /// Whether a clause of this interface, or of one nested in it, is
    /// uncertain in the sense of
    /// [`UnitVerdicts::uncertain_contracts`](crate::UnitVerdicts::uncertain_contracts).
    pub fn uncertain_contracts(&self) -> bool {
        let Some(old) = &self.old else {
            return false;
        };
        uncertain_contracts(
            self.unit,
            self.old_packages,
            self.new_packages,
            |before, after| has_shape(old, before) || has_shape(&self.new, after),
            || OneSided {
                old: old
                    .decls
                    .keys()
                    .any(|key| !self.new.decls.contains_key(key)),
                new: self
                    .new
                    .decls
                    .keys()
                    .any(|key| !old.decls.contains_key(key)),
            },
        )
    }

    /// Whether the hash moved and `changes` holds no change that concerns this
    /// interface, other than one of documentation or of the provisional flag,
    /// which are not part of an interface hash. The comparison then missed the
    /// cause, so nothing is proved about the earlier hashes.
    ///
    /// This does not look for the cause of the movement: any other change that
    /// concerns the interface is enough, one that cannot be attributed
    /// included, and it can hide a second cause that was not reported.
    pub fn moved_without_cause(&self, changes: &[Change]) -> bool {
        self.old_hash != Some(self.hash)
            && !changes.iter().any(|change| {
                !matches!(
                    change.category,
                    Category::DocOnly | Category::InterfaceFrozen
                ) && self.concerned_by(change)
            })
    }

    fn worst(&self, changes: &[Change], verdict: impl Fn(&Change) -> Verdict) -> Verdict {
        changes
            .iter()
            .filter(|change| self.concerned_by(change))
            .map(verdict)
            .max()
            .unwrap_or(Verdict::Identical)
    }

    fn sides(&self) -> impl Iterator<Item = &InterfaceReach<'_>> {
        self.old.iter().chain([&self.new])
    }

    fn holds(&self, package: &str, name: &str) -> bool {
        self.sides().any(|side| {
            side.decls.contains_key(&(package, name))
                || side
                    .shapes
                    .iter()
                    .any(|(home, shape)| home.name == package && shape.name == name)
        })
    }

    fn reads(&self, package: &str) -> bool {
        self.sides().any(|side| {
            side.decls.keys().any(|(home, _)| *home == package)
                || side.shapes.iter().any(|(home, _)| home.name == package)
        })
    }
}

fn has_shape(reach: &InterfaceReach<'_>, (home, shape): (&Package, &InterfaceShape<'_>)) -> bool {
    reach.shapes.iter().any(|(package, held)| {
        package.name == home.name
            && held.name == shape.name
            && held.is_inline() == shape.is_inline()
    })
}

#[cfg(test)]
mod tests {
    use ridl_ir::v2::{
        CommandDef, ConstDef, Contract, ContractExpr, Decl, EventDef, Interface, NestedMember,
        RetiredInterface, Service, ServiceShape, TypeDef, contract_expr, decl, service_shape,
    };

    use super::*;

    fn event(name: &str, payload: &str) -> Decl {
        Decl {
            name: name.to_owned(),
            kind: Some(decl::Kind::EventDef(EventDef {
                payload: payload.to_owned(),
                ..Default::default()
            })),
            ..Default::default()
        }
    }

    fn nested(name: &str, target: &str) -> Decl {
        Decl {
            name: name.to_owned(),
            kind: Some(decl::Kind::NestedMember(NestedMember {
                interface_ref: target.to_owned(),
                ..Default::default()
            })),
            ..Default::default()
        }
    }

    fn interface(name: &str, number: u32, interactions: Vec<Decl>) -> Interface {
        Interface {
            name: name.to_owned(),
            number,
            interactions,
            ..Default::default()
        }
    }

    fn package(unit: &str, name: &str, types: &[&str], interfaces: Vec<Interface>) -> Package {
        let scalar = |name: &&str| Decl {
            name: (*name).to_owned(),
            kind: Some(decl::Kind::TypeDef(TypeDef::default())),
            ..Default::default()
        };
        Package {
            name: name.to_owned(),
            unit: unit.to_owned(),
            decls: types.iter().map(scalar).collect(),
            interfaces,
            ..Default::default()
        }
    }

    fn change(path: &str, category: Category, verdict: Verdict) -> Change {
        Change {
            path: path.to_owned(),
            category,
            verdict,
            before: None,
            after: None,
            old_ordinal: None,
            old_was_tombstone: false,
            pattern_sides: (false, false),
        }
    }

    /// The numbers of the interfaces of the unit `u` that a change at `path`
    /// concerns.
    fn concerned(old: &[Package], new: &[Package], path: &str) -> Vec<u32> {
        let old: Vec<_> = old.iter().collect();
        let new: Vec<_> = new.iter().collect();
        let change = change(path, Category::PayloadChanged, Verdict::Breaking);
        compare_interfaces("u", &old, &old, &new)
            .iter()
            .filter(|interface| interface.concerned_by(&change))
            .map(|interface| interface.number)
            .collect()
    }

    /// Interface 1 reaches `dep.Shared` and `u.Own`, 2 reaches `dep.Shared`,
    /// 3 reaches nothing. `dep.Spare` and the unit `other` are not reached.
    fn unit() -> Vec<Package> {
        vec![
            package(
                "u",
                "u",
                &["Own", "Loose"],
                vec![
                    interface("A", 1, vec![event("e", "dep.Shared"), event("f", "Own")]),
                    interface("B", 2, vec![event("e", "dep.Shared")]),
                    interface("C", 3, vec![]),
                ],
            ),
            package("dep", "dep", &["Shared", "Spare"], vec![]),
            package("other", "other", &["T"], vec![interface("X", 1, vec![])]),
        ]
    }

    #[test]
    fn a_change_concerns_the_interface_and_what_it_reaches() {
        let unit = unit();
        for (path, expected) in [
            ("u/A", &[1][..]),
            ("u/B/e", &[2]),
            ("u/Own", &[1]),
            ("dep/Shared/member", &[1, 2]),
            ("u/Loose", &[]),
            ("dep/Spare", &[]),
            ("other/X", &[]),
            ("other/T", &[]),
        ] {
            assert_eq!(concerned(&unit, &unit, path), expected, "{path}");
        }
    }

    #[test]
    fn a_change_concerns_what_either_side_reaches() {
        let old = unit();
        let mut new = unit();
        // Interface 1 reaches `Loose` in place of `Own`.
        new[0].interfaces[0].interactions[1] = event("f", "Loose");
        assert_eq!(concerned(&old, &new, "u/Own"), [1], "the old side");
        assert_eq!(concerned(&old, &new, "u/Loose"), [1], "the new side");
    }

    #[test]
    fn a_change_to_a_package_concerns_its_interfaces_and_those_that_reach_it() {
        let mut unit = unit();
        unit.push(package(
            "u",
            "u.sub",
            &[],
            vec![interface("D", 4, vec![event("e", "dep.Shared")])],
        ));
        assert_eq!(concerned(&unit, &unit, "u"), [1, 2, 3]);
        assert_eq!(concerned(&unit, &unit, "u.sub"), [4]);
        assert_eq!(concerned(&unit, &unit, "dep"), [1, 2, 4]);
        assert_eq!(concerned(&unit, &unit, "other"), [0; 0]);
    }

    #[test]
    fn a_change_that_cannot_be_attributed_concerns_every_interface() {
        let unit = unit();
        for path in ["", "gone", "gone/A", "u/Gone", "other/Gone/member"] {
            assert_eq!(concerned(&unit, &unit, path), [1, 2, 3], "{path:?}");
        }
    }

    #[test]
    fn a_change_in_a_nested_interface_concerns_the_outer_ones_at_any_depth() {
        let old = vec![
            package(
                "u",
                "u",
                &[],
                vec![
                    interface("Outer", 1, vec![nested("m", "Middle")]),
                    interface("Middle", 2, vec![nested("i", "u.sub.Inner")]),
                    interface("Alone", 3, vec![]),
                ],
            ),
            package(
                "u",
                "u.sub",
                &["T"],
                vec![interface("Inner", 4, vec![event("e", "T")])],
            ),
        ];
        assert_eq!(concerned(&old, &old, "u.sub/Inner/e"), [1, 2, 4]);
        assert_eq!(concerned(&old, &old, "u.sub/T"), [1, 2, 4]);
        assert_eq!(concerned(&old, &old, "u.sub"), [1, 2, 4]);
        assert_eq!(concerned(&old, &old, "u/Middle"), [1, 2]);

        // The same when one side only nests it.
        let mut new = old.clone();
        new[0].interfaces[1].interactions.clear();
        assert_eq!(concerned(&old, &new, "u.sub/Inner/e"), [1, 2, 4]);
        assert_eq!(concerned(&new, &old, "u.sub/Inner/e"), [1, 2, 4]);
    }

    #[test]
    fn the_number_identifies_an_interface_that_moved_and_was_renamed() {
        let old = vec![package(
            "u",
            "u",
            &[],
            vec![interface("A", 1, vec![]), interface("B", 2, vec![])],
        )];
        let new = vec![
            package("u", "u", &[], vec![interface("B", 2, vec![])]),
            package("u", "u.sub", &[], vec![interface("New", 1, vec![])]),
        ];
        assert_eq!(concerned(&old, &new, "u/A"), [1], "the old name");
        assert_eq!(concerned(&old, &new, "u.sub/New"), [1], "the new name");
        let (old, new): (Vec<_>, Vec<_>) = (old.iter().collect(), new.iter().collect());
        let compared = compare_interfaces("u", &old, &old, &new);
        assert_eq!(compared[0].name, "sub.New");
        assert!(compared[0].old_hash.is_some());
    }

    #[test]
    fn a_change_to_a_service_concerns_its_inline_shape() {
        let mut unit = unit();
        let inline = interface("", 5, vec![event("e", "Loose")]);
        unit[0].services = vec![
            Service {
                name: "u.Api".to_owned(),
                shapes: vec![ServiceShape {
                    kind: Some(service_shape::Kind::Inline(inline)),
                }],
                ..Default::default()
            },
            Service {
                name: "u.Composed".to_owned(),
                ..Default::default()
            },
        ];
        assert_eq!(concerned(&unit, &unit, "u/u.Api"), [5]);
        assert_eq!(concerned(&unit, &unit, "u/u.Api/e"), [5]);
        assert_eq!(concerned(&unit, &unit, "u/Loose"), [5]);
        assert_eq!(concerned(&unit, &unit, "u/u.Composed"), [0; 0]);
    }

    /// The old hash is what a history has to start with, so a number that did
    /// not identify one published interface has none.
    #[test]
    fn a_number_without_one_published_interface_has_no_old_hash() {
        let new = unit();
        let old_hash = |old: &[Package]| {
            let old: Vec<_> = old.iter().collect();
            let new: Vec<_> = new.iter().collect();
            let compared = compare_interfaces("u", &old, &old, &new);
            let first = compared.iter().find(|interface| interface.number == 1);
            first.expect("interface 1").old_hash
        };
        assert!(old_hash(&new).is_some());

        let mut absent = unit();
        absent[0].interfaces.remove(0);
        assert_eq!(old_hash(&absent), None, "absent");

        let mut retired = unit();
        retired[0].retired = vec![RetiredInterface {
            name: "A".to_owned(),
            number: 1,
        }];
        assert_eq!(old_hash(&retired), None, "retired");

        let mut shared = unit();
        shared[0].interfaces[1].number = 1;
        assert_eq!(old_hash(&shared), None, "two interfaces");

        let old: Vec<_> = new.iter().collect();
        let remote_only = compare_interfaces("u", &old[1..], &old, &old);
        assert_eq!(remote_only[0].old_hash, None, "not compared");
    }

    /// A command with the clause `LIMIT`, and the tree that resolves it to
    /// `canonical` when that is given.
    fn guarded(canonical: Option<&str>) -> Decl {
        let tree = canonical.map(|canonical| ContractExpr {
            kind: contract_expr::Kind::Constant as i32,
            token: "LIMIT".to_owned(),
            canonical: canonical.to_owned(),
            ..Default::default()
        });
        Decl {
            name: "set".to_owned(),
            kind: Some(decl::Kind::CommandDef(CommandDef {
                contracts: vec![Contract {
                    source: "LIMIT".to_owned(),
                    tree,
                    ..Default::default()
                }],
                ..Default::default()
            })),
            ..Default::default()
        }
    }

    /// The numbers of the interfaces of `u` with an uncertain clause.
    fn uncertain(old: &[Package], new: &[Package]) -> Vec<u32> {
        let (old, new): (Vec<_>, Vec<_>) = (old.iter().collect(), new.iter().collect());
        compare_interfaces("u", &old, &old, &new)
            .iter()
            .filter(|interface| interface.uncertain_contracts())
            .map(|interface| interface.number)
            .collect()
    }

    #[test]
    fn an_uncertain_clause_of_a_nested_interface_concerns_the_outer_ones() {
        let side = |clause: Decl| {
            vec![package(
                "u",
                "u",
                &[],
                vec![
                    interface("Inner", 1, vec![clause]),
                    interface("Middle", 2, vec![nested("m", "Inner")]),
                    interface("Outer", 3, vec![nested("n", "Middle")]),
                    interface("Other", 4, vec![]),
                ],
            )]
        };
        let (old, new) = (side(guarded(None)), side(guarded(Some("dep.LIMIT"))));
        assert_eq!(uncertain(&old, &new), [1, 2, 3]);
        assert_eq!(uncertain(&new, &old), [1, 2, 3], "the other direction");
    }

    /// The text of the clause proves its own constant. It may name more than
    /// the tree, so a declaration that only the text side reaches makes it
    /// uncertain, for the interface that reaches it.
    #[test]
    fn a_declaration_that_only_the_text_side_reaches_makes_a_clause_uncertain() {
        let side = |clause: fn() -> Decl, first: Vec<Decl>| {
            let interactions = first.into_iter().chain([clause()]).collect();
            let mut own = package(
                "u",
                "u",
                &["Own"],
                vec![
                    interface("A", 1, interactions),
                    interface("B", 2, vec![clause()]),
                ],
            );
            own.decls.push(Decl {
                name: "LIMIT".to_owned(),
                kind: Some(decl::Kind::ConstDef(ConstDef::default())),
                ..Default::default()
            });
            vec![own]
        };
        let text = || guarded(None);
        let tree = || guarded(Some("u.LIMIT"));
        let more = || vec![event("e", "Own")];
        let uncertain = |old: Vec<Package>, new: Vec<Package>| uncertain(&old, &new);
        let none: [u32; 0] = [];
        assert_eq!(uncertain(side(text, more()), side(tree, more())), none);
        assert_eq!(uncertain(side(text, more()), side(tree, vec![])), [1]);
        assert_eq!(uncertain(side(text, vec![]), side(tree, more())), none);
        assert_eq!(uncertain(side(tree, vec![]), side(text, more())), [1]);
        assert_eq!(uncertain(side(tree, more()), side(text, vec![])), none);
    }

    #[test]
    fn a_hash_that_moved_needs_a_change_that_can_move_it() {
        let old = unit();
        let mut new = unit();
        new[0].interfaces[1].interactions.push(event("g", "Own"));
        let (old, new): (Vec<_>, Vec<_>) = (old.iter().collect(), new.iter().collect());
        let compared = compare_interfaces("u", &old, &old, &new);
        let second = &compared[1];
        let moved_by = |path: &str, category| {
            !second.moved_without_cause(&[change(path, category, Verdict::Compatible)])
        };
        assert!(moved_by("u/B/g", Category::InteractionAppended));
        assert!(!moved_by("u/A/g", Category::InteractionAppended));
        assert!(!moved_by("u/B", Category::DocOnly));
        assert!(!moved_by("u/B", Category::InterfaceFrozen));
        assert!(second.moved_without_cause(&[]));
        assert!(!compared[0].moved_without_cause(&[]), "an unchanged hash");
    }

    #[test]
    fn a_compatible_change_that_does_not_compose_is_breaking_for_the_history_only() {
        let unit = unit();
        let unit: Vec<_> = unit.iter().collect();
        let compared = compare_interfaces("u", &unit, &unit, &unit);
        let opened = [change("u/Own", Category::EnumOpened, Verdict::Compatible)];
        assert_eq!(compared[0].verdict(&opened), Verdict::Compatible);
        assert_eq!(compared[0].history_verdict(&opened), Verdict::Breaking);
        assert_eq!(compared[1].history_verdict(&opened), Verdict::Identical);
    }
}
