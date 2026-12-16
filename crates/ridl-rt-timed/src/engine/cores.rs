//! One timing core per interface number of a wrapper's subtree.

use alloc::vec::Vec;

use ridl_rt::contract::{InterfaceNo, Ordinal};
use ridl_rt::error::Contract;
use ridl_rt::port::RaiseError;
use ridl_rt::sample::Timestamp;
use ridl_rt::trace::TraceContext;

use super::{Admit, Core, DeferredError, DrainReport, Send, Staged, Write};
use crate::options::TimingOptions;
use crate::plan::{MemberPlan, Micros};

/// The cores of a wrapper: the core of the outer interface first, then one
/// per nested instance, in subtree order.
///
/// Each core is the unchanged [`Core`] of its number, so the timing state of
/// an interaction is keyed by the interface number, then by the ordinal. The
/// methods are those of `Core` with the interface number added where a method
/// names a member. A number that has no core is ignored, or refused with
/// `Contract::UnknownInteraction` where the method returns a result.
pub(crate) struct Cores {
    cores: Vec<(InterfaceNo, Core)>,
}

impl Cores {
    /// Builds one core per entry, in the order of `planned`.
    pub(crate) fn new(
        planned: Vec<(InterfaceNo, Vec<(Ordinal, MemberPlan)>)>,
        opts: &TimingOptions,
    ) -> Cores {
        Cores {
            cores: planned
                .into_iter()
                .map(|(number, plan)| (number, Core::new(plan, opts)))
                .collect(),
        }
    }

    /// The interface numbers, in subtree order.
    #[cfg(test)]
    pub(crate) fn numbers(&self) -> impl Iterator<Item = InterfaceNo> + '_ {
        self.cores.iter().map(|(number, _)| *number)
    }

    fn core(&self, iface: InterfaceNo) -> Option<&Core> {
        self.cores
            .iter()
            .find(|(number, _)| *number == iface)
            .map(|(_, core)| core)
    }

    fn core_mut(&mut self, iface: InterfaceNo) -> Option<&mut Core> {
        self.cores
            .iter_mut()
            .find(|(number, _)| *number == iface)
            .map(|(_, core)| core)
    }

    /// A clone's commit: the staged writes of each number reach the core of
    /// that number. The sends follow subtree order.
    pub(crate) fn on_commit(
        &mut self,
        staged: Vec<((InterfaceNo, Ordinal), Write)>,
        now: Micros,
    ) -> Vec<(InterfaceNo, Send)> {
        let mut out = Vec::new();
        for (number, core) in &mut self.cores {
            let writes: Vec<(Ordinal, Write)> = staged
                .iter()
                .filter(|((iface, _), _)| iface == number)
                .map(|((_, ordinal), write)| (*ordinal, write.clone()))
                .collect();
            if writes.is_empty() {
                continue;
            }
            out.extend(
                core.on_commit(Staged(writes), now)
                    .0
                    .into_iter()
                    .map(|send| (*number, send)),
            );
        }
        out
    }

    /// The timer woke up: every core sends what has come due.
    pub(crate) fn due(&mut self, now: Micros) -> Vec<(InterfaceNo, Send)> {
        let mut out = Vec::new();
        for (number, core) in &mut self.cores {
            out.extend(core.due(now).0.into_iter().map(|send| (*number, send)));
        }
        out
    }

    /// The earliest deadline of any core.
    pub(crate) fn next_deadline(&self) -> Option<Micros> {
        self.cores
            .iter()
            .filter_map(|(_, core)| core.next_deadline())
            .min()
    }

    /// Whether any core holds a value.
    pub(crate) fn has_pending(&self) -> bool {
        self.cores.iter().any(|(_, core)| core.has_pending())
    }

    /// Starts the drain of every core at `now`.
    pub(crate) fn begin_drain(&mut self, now: Micros) {
        for (_, core) in &mut self.cores {
            core.begin_drain(now);
        }
    }

    /// The occurrences that wait in the queues of every core.
    pub(crate) fn queued(&self) -> usize {
        self.cores.iter().map(|(_, core)| core.queued()).sum()
    }

    /// What was dropped, refused or failed: the report of the outer core, with
    /// `nested` holding the report of each instance whose report is not the
    /// default, in subtree order.
    pub(crate) fn report(&self) -> DrainReport {
        let mut cores = self.cores.iter();
        let mut report = cores
            .next()
            .map(|(_, core)| core.report().clone())
            .expect("a wrapper has the core of its outer interface");
        report.nested = cores
            .filter(|(_, core)| *core.report() != DrainReport::default())
            .map(|(number, core)| (*number, core.report().clone()))
            .collect();
        report
    }

    /// See [`Core::on_raise`]. A number that has no core is refused with
    /// `Contract::UnknownInteraction`.
    pub(crate) fn on_raise(
        &mut self,
        iface: InterfaceNo,
        ordinal: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
        stamp: Timestamp,
        now: Micros,
    ) -> Result<Admit, RaiseError> {
        match self.core_mut(iface) {
            Some(core) => core.on_raise(ordinal, bytes, trace, stamp, now),
            None => Err(RaiseError::Contract(Contract::UnknownInteraction)),
        }
    }

    /// See [`Core::on_inner_busy`].
    pub(crate) fn on_inner_busy(
        &mut self,
        iface: InterfaceNo,
        ordinal: Ordinal,
        send: Send,
        now: Micros,
    ) {
        if let Some(core) = self.core_mut(iface) {
            core.on_inner_busy(ordinal, send, now);
        }
    }

    /// See [`Core::on_inner_sent`].
    pub(crate) fn on_inner_sent(&mut self, iface: InterfaceNo, ordinal: Ordinal) {
        if let Some(core) = self.core_mut(iface) {
            core.on_inner_sent(ordinal);
        }
    }

    /// See [`Core::on_raise_refused`].
    pub(crate) fn on_raise_refused(&mut self, iface: InterfaceNo, ordinal: Ordinal) {
        if let Some(core) = self.core_mut(iface) {
            core.on_raise_refused(ordinal);
        }
    }

    /// See [`Core::room_freed`]. A number that has no core has no room.
    pub(crate) fn room_freed(&self, iface: InterfaceNo, ordinal: Ordinal) -> bool {
        self.core(iface)
            .is_some_and(|core| core.room_freed(ordinal))
    }

    /// See [`Core::admit_after`].
    pub(crate) fn admit_after(
        &self,
        iface: InterfaceNo,
        ordinal: Ordinal,
        now: Micros,
    ) -> Option<Micros> {
        self.core(iface)?.admit_after(ordinal, now)
    }

    /// See [`Core::inner_retry`].
    pub(crate) fn inner_retry(&self, iface: InterfaceNo, ordinal: Ordinal) -> Option<Micros> {
        self.core(iface)?.inner_retry(ordinal)
    }

    /// See [`Core::on_send_failed`].
    pub(crate) fn on_send_failed(
        &mut self,
        iface: InterfaceNo,
        ordinal: Ordinal,
        err: DeferredError,
        now: Micros,
    ) {
        if let Some(core) = self.core_mut(iface) {
            core.on_send_failed(ordinal, err, now);
        }
    }

    /// See [`Core::take_error`].
    pub(crate) fn take_error(
        &mut self,
        iface: InterfaceNo,
        ordinal: Ordinal,
    ) -> Option<DeferredError> {
        self.core_mut(iface)?.take_error(ordinal)
    }
}
