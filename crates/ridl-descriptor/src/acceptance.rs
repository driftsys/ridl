//! Acceptance of one app interface by a platform catalog.
//!
//! The caller selects a verified platform catalog by name. Apply these rules
//! in order for each interface in the app table for that catalog.
//!
//! 1. Equal catalog hashes accept every platform interface in every role. The
//!    catalog hash covers the interface numbers, so the number is not looked up.
//! 2. If each table has at least one interface hash, compare by number.
//!    Equal interface hashes allow every role. An earlier hash listed by
//!    that platform interface allows only an app that requires it exclusively.
//!    Refuse all other combinations, including absent or retired numbers,
//!    missing hashes on either side and separately requested nested instances.
//!    The outer interface covers its nested instances.
//! 3. Otherwise defer the entire table to the runtime's catalog rule.

use crate::CatalogRef;

/// The decision for one interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The app can use the interface in this role.
    Accepted,
    /// The interface or role is incompatible.
    Refused,
    /// Apply the runtime's whole-catalog rule.
    WholeCatalog,
}

/// Decide for one app row. Keep `app_has_hashes` constant across the table.
/// Set `requires_only` to false for providers, combined roles and unknown roles.
///
/// # Panics
///
/// Accessors must succeed. Pass a catalog returned by [`crate::verify`].
pub fn decide(
    platform: CatalogRef<'_>,
    app_catalog: &[u8; 32],
    app_has_hashes: bool,
    number: u32,
    hash: Option<&[u8; 32]>,
    requires_only: bool,
) -> Verdict {
    if platform.hash().expect("verified") == app_catalog {
        return Verdict::Accepted;
    }
    let rows = platform.interfaces().expect("verified");
    if !app_has_hashes
        || !rows
            .iter()
            .any(|row| row.expect("verified").hash().expect("verified").is_some())
    {
        return Verdict::WholeCatalog;
    }
    let Some(hash) = hash else {
        return Verdict::Refused;
    };
    // The verifier permits a number that is both listed and retired.
    let retired = platform.retired().expect("verified");
    if retired
        .iter()
        .any(|row| row.expect("verified").number().expect("verified") == number)
    {
        return Verdict::Refused;
    }
    for row in rows {
        let row = row.expect("verified");
        if row.number().expect("verified") != number {
            continue;
        }
        // The verifier permits a hash on a nested row, which no tool writes.
        if row.nested_in().expect("verified").is_some() {
            return Verdict::Refused;
        }
        let Some(current) = row.hash().expect("verified") else {
            return Verdict::Refused;
        };
        if current == hash
            || requires_only
                && row.compatible().expect("verified").is_some_and(|earlier| {
                    earlier
                        .iter()
                        .any(|entry| entry.expect("verified").hash().expect("verified") == hash)
                })
        {
            return Verdict::Accepted;
        }
        return Verdict::Refused;
    }
    Verdict::Refused
}
