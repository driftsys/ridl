//! `NestedMember` and `Instance`: the typed handle of one instance of a nested
//! interface member.

#![forbid(unsafe_code)]

use ridl_rt::contract::{
    CatalogHash, CatalogRef, Instance, Interface, InterfaceNo, Member, NestedMember,
};

static CATALOG: CatalogRef = CatalogRef {
    name: "nested",
    hash: CatalogHash([0; 32]),
};

struct Outer;
struct Inner;

impl Interface for Outer {
    const CATALOG: &'static CatalogRef = &CATALOG;
    const NUMBER: InterfaceNo = InterfaceNo(1);
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Outer";
    const MEMBERS: &'static [Member] = &[];
}

impl Interface for Inner {
    const CATALOG: &'static CatalogRef = &CATALOG;
    const NUMBER: InterfaceNo = InterfaceNo(2);
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Inner";
    const MEMBERS: &'static [Member] = &[];
}

/// A member with three instances whose numbers are neither contiguous nor
/// ordered by index.
struct Slots;

impl NestedMember for Slots {
    type Outer = Outer;
    type Iface = Inner;
    const INSTANCES: &'static [InterfaceNo] = &[InterfaceNo(7), InterfaceNo(4), InterfaceNo(9)];
}

/// A member of the named form, with one instance.
struct Slot0;

impl NestedMember for Slot0 {
    type Outer = Outer;
    type Iface = Inner;
    const INSTANCES: &'static [InterfaceNo] = &[InterfaceNo(5)];
}

#[test]
fn an_index_gives_the_number_at_that_index() {
    assert_eq!(
        Instance::<Slots>::new(0).map(Instance::number),
        Some(InterfaceNo(7))
    );
    assert_eq!(
        Instance::<Slots>::new(1).map(Instance::number),
        Some(InterfaceNo(4))
    );
    assert_eq!(
        Instance::<Slots>::new(2).map(Instance::number),
        Some(InterfaceNo(9))
    );
}

#[test]
fn an_index_past_the_count_gives_none() {
    assert!(Instance::<Slots>::new(3).is_none());
    assert!(Instance::<Slots>::new(usize::MAX).is_none());
    assert!(Instance::<Slot0>::new(1).is_none());
}

#[test]
fn new_is_usable_in_a_const() {
    const SECOND: Option<Instance<Slots>> = Instance::new(1);
    assert_eq!(SECOND.map(Instance::number), Some(InterfaceNo(4)));
}

#[test]
fn an_instance_is_copy_and_prints_its_number() {
    let i = Instance::<Slot0>::new(0).unwrap();
    let j = i;
    assert_eq!(i.number(), j.number());
    assert!(format!("{i:?}").contains('5'));
}

/// The handle at index 1 of `Slots` prints its own number, 4, and not the
/// number 7 of the instance at index 0.
#[test]
fn an_instance_prints_the_number_it_holds() {
    let i = Instance::<Slots>::new(1).unwrap();
    let printed = format!("{i:?}");
    assert!(printed.contains('4'), "{printed}");
    assert!(!printed.contains('7'), "{printed}");
}
