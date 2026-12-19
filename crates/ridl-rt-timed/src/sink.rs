//! `futures_sink::Sink` adapters for one signal or one event of a [`Timed`].
//!
//! A sink is built from a clone of the wrapper and the interaction marker
//! type `M` that the generated code emits for the member, so the sink knows
//! the ordinal, encodes the value and can see the queue of its event. The
//! sink is a clone of the wrapper: dropping it after `poll_close` is what lets
//! the timer return.
//!
//! One generic method name cannot cover both kinds on stable Rust, because a
//! marker that implements `Signal` and a marker that implements `Event` would
//! need overlapping implementations. The methods are therefore
//! [`Timed::signal_sink`] and [`Timed::event_sink`]. A member of a nested
//! instance has its own pair, [`Timed::signal_sink_in`] and
//! [`Timed::event_sink_in`], which write under the interface number of the
//! instance.

use core::fmt;
use core::marker::PhantomData;
use core::pin::Pin;
use core::task::{Context, Poll};
use std::vec::Vec;

use futures_sink::Sink;
use ridl_rt::contract::{
    Event, Instance, Interaction, Interface, InterfaceNo, NestedMember, Signal,
};
use ridl_rt::payload::{EncodeError, Payload, Ref};
use ridl_rt::port::{Clock, Encoded, EventRaiseAt, RaiseError, SignalWriter, WriteError};

use crate::timed::Timed;

/// Why a sink refused an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SinkError {
    /// The value did not encode, for example because a constraint of its type
    /// does not hold.
    Encode(EncodeError),
    /// The wrapper refused a signal value.
    Write(WriteError),
    /// The wrapper refused an event occurrence. A sink that waits for
    /// `poll_ready` before each `start_send` never gets `Busy` here, because
    /// it waits while the wrapper answers `Busy`; a `start_send` that skips
    /// `poll_ready` while an occurrence is buffered gets `Busy`.
    Raise(RaiseError),
}

impl fmt::Display for SinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SinkError::Encode(err) => write!(f, "the value did not encode: {err:?}"),
            SinkError::Write(err) => write!(f, "the signal value was refused: {err:?}"),
            SinkError::Raise(err) => write!(f, "the event occurrence was refused: {err:?}"),
        }
    }
}

impl std::error::Error for SinkError {}

/// A sink for the values of signal `M`. `start_send` stages the value on its
/// clone of the wrapper, and `poll_flush` and `poll_close` commit.
pub struct SignalSink<I, W, M> {
    port: Timed<I, W>,
    iface: InterfaceNo,
    marker: PhantomData<fn() -> M>,
}

/// A sink for the occurrences of event `M`. It holds one occurrence in a
/// buffer of its own, so that `start_send` never fails because another sink
/// took the last place in the queue after `poll_ready`.
pub struct OccurrenceSink<I, W, M> {
    port: Timed<I, W>,
    iface: InterfaceNo,
    buffered: Option<Vec<u8>>,
    marker: PhantomData<fn() -> M>,
}

impl<I: Interface, W> Timed<I, W> {
    /// A sink for signal `M`, built from this clone. The signal has to be a
    /// member of the interface `I` itself.
    /// [`signal_sink_in`](Self::signal_sink_in) builds the sink of a signal of
    /// a nested instance. A flush or a close commits every write that this sink
    /// staged on its own clone of the wrapper.
    pub fn signal_sink<M>(self) -> SignalSink<I, W, M>
    where
        M: Signal + Interaction<Iface = I>,
    {
        SignalSink {
            port: self,
            iface: I::NUMBER,
            marker: PhantomData,
        }
    }

    /// A sink for event `M`, built from this clone. The event has to be a
    /// member of the interface `I` itself.
    /// [`event_sink_in`](Self::event_sink_in) builds the sink of an event of a
    /// nested instance.
    pub fn event_sink<M>(self) -> OccurrenceSink<I, W, M>
    where
        M: Event + Interaction<Iface = I>,
    {
        OccurrenceSink {
            port: self,
            iface: I::NUMBER,
            buffered: None,
            marker: PhantomData,
        }
    }

    /// A sink for the signal `M` of one instance of the nested member `N` of
    /// `I`, built from this clone. The sink writes under the interface number
    /// of the instance, so another instance of `N`, and the signal of `I` that
    /// has the same ordinal, are not written. A flush or a close commits every
    /// write that this sink staged on its own clone of the wrapper.
    ///
    /// The same call compiles when the signal belongs to the nested interface
    /// and the member belongs to the wrapped interface:
    ///
    /// ```
    /// # use ridl_rt_timed::TimedExt;
    /// # use ridl_rt::contract::{Instance, Interface, NestedMember, Signal};
    /// # fn check<I: Interface, W, N, M>(timed: ridl_rt_timed::Timed<I, W>, slot: Instance<N>)
    /// # where N: NestedMember<Outer = I>, M: Signal<Iface = N::Iface> {
    /// let _ = timed.signal_sink_in::<M, N>(slot);
    /// # }
    /// ```
    ///
    /// ```compile_fail,E0271
    /// # use ridl_rt_timed::TimedExt;
    /// # use ridl_rt::contract::{Instance, Interface, NestedMember, Signal};
    /// # fn check<I: Interface, W, N, M>(timed: ridl_rt_timed::Timed<I, W>, slot: Instance<N>)
    /// # where N: NestedMember<Outer = I>, M: Signal<Iface = I> {
    /// // `M` is a signal of the outer interface, not of the nested one.
    /// let _ = timed.signal_sink_in::<M, N>(slot);
    /// # }
    /// ```
    ///
    /// ```compile_fail,E0271
    /// # use ridl_rt_timed::TimedExt;
    /// # use ridl_rt::contract::{Instance, Interface, NestedMember, Signal};
    /// # fn check<I: Interface, O: Interface, W, N, M>(timed: ridl_rt_timed::Timed<I, W>, slot: Instance<N>)
    /// # where N: NestedMember<Outer = O>, M: Signal<Iface = N::Iface> {
    /// // `N` is a nested member of another outer interface.
    /// let _ = timed.signal_sink_in::<M, N>(slot);
    /// # }
    /// ```
    pub fn signal_sink_in<M, N>(self, instance: Instance<N>) -> SignalSink<I, W, M>
    where
        N: NestedMember<Outer = I>,
        M: Signal + Interaction<Iface = N::Iface>,
    {
        SignalSink {
            port: self,
            iface: instance.number(),
            marker: PhantomData,
        }
    }

    /// A sink for the event `M` of one instance of the nested member `N` of
    /// `I`, built from this clone. The sink raises under the interface number
    /// of the instance, so another instance of `N`, and the event of `I` that
    /// has the same ordinal, do not receive the occurrence.
    ///
    /// The same call compiles when the event belongs to the nested interface
    /// and the member belongs to the wrapped interface:
    ///
    /// ```
    /// # use ridl_rt_timed::TimedExt;
    /// # use ridl_rt::contract::{Event, Instance, Interface, NestedMember};
    /// # fn check<I: Interface, W, N, M>(timed: ridl_rt_timed::Timed<I, W>, slot: Instance<N>)
    /// # where N: NestedMember<Outer = I>, M: Event<Iface = N::Iface> {
    /// let _ = timed.event_sink_in::<M, N>(slot);
    /// # }
    /// ```
    ///
    /// ```compile_fail,E0271
    /// # use ridl_rt_timed::TimedExt;
    /// # use ridl_rt::contract::{Event, Instance, Interface, NestedMember};
    /// # fn check<I: Interface, W, N, M>(timed: ridl_rt_timed::Timed<I, W>, slot: Instance<N>)
    /// # where N: NestedMember<Outer = I>, M: Event<Iface = I> {
    /// // `M` is an event of the outer interface, not of the nested one.
    /// let _ = timed.event_sink_in::<M, N>(slot);
    /// # }
    /// ```
    ///
    /// ```compile_fail,E0271
    /// # use ridl_rt_timed::TimedExt;
    /// # use ridl_rt::contract::{Event, Instance, Interface, NestedMember};
    /// # fn check<I: Interface, O: Interface, W, N, M>(timed: ridl_rt_timed::Timed<I, W>, slot: Instance<N>)
    /// # where N: NestedMember<Outer = O>, M: Event<Iface = N::Iface> {
    /// // `N` is a nested member of another outer interface.
    /// let _ = timed.event_sink_in::<M, N>(slot);
    /// # }
    /// ```
    pub fn event_sink_in<M, N>(self, instance: Instance<N>) -> OccurrenceSink<I, W, M>
    where
        N: NestedMember<Outer = I>,
        M: Event + Interaction<Iface = N::Iface>,
    {
        OccurrenceSink {
            port: self,
            iface: instance.number(),
            buffered: None,
            marker: PhantomData,
        }
    }
}

impl<I, W, M> Sink<M::Payload> for SignalSink<I, W, M>
where
    I: Interface,
    W: SignalWriter + Encoded,
    M: Signal,
    M::Payload: Payload<W::Encoding>,
{
    type Error = SinkError;

    fn poll_ready(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<(), SinkError>> {
        Poll::Ready(Ok(()))
    }

    fn start_send(self: Pin<&mut Self>, item: M::Payload) -> Result<(), SinkError> {
        let this = self.get_mut();
        let mut buffer = <M::Payload as Payload<W::Encoding>>::BUFFER;
        let encoded = Ref::<M::Payload, W::Encoding>::encode(&item, buffer.as_mut())
            .map_err(SinkError::Encode)?;
        this.port
            .set(this.iface, M::MEMBER.ordinal, encoded.bytes())
            .map_err(SinkError::Write)
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<(), SinkError>> {
        self.get_mut().port.commit();
        Poll::Ready(Ok(()))
    }

    fn poll_close(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<(), SinkError>> {
        self.poll_flush(cx)
    }
}

impl<I, W, M> OccurrenceSink<I, W, M>
where
    I: Interface,
    W: EventRaiseAt + Clock,
    M: Event,
{
    /// Raises the buffered occurrence. `Busy` leaves it in the buffer and
    /// registers the waker, so that a place that frees wakes the task.
    fn push(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), SinkError>> {
        let Some(bytes) = self.buffered.take() else {
            return Poll::Ready(Ok(()));
        };
        let raised = self.port.raise_waiting(
            self.iface,
            M::MEMBER.ordinal,
            &bytes,
            None,
            Some(cx.waker()),
        );
        match raised {
            Ok(()) => Poll::Ready(Ok(())),
            Err(RaiseError::Busy) => {
                self.buffered = Some(bytes);
                Poll::Pending
            }
            // Another answer is final, so the occurrence is not kept.
            Err(err) => Poll::Ready(Err(SinkError::Raise(err))),
        }
    }
}

impl<I, W, M> Sink<M::Payload> for OccurrenceSink<I, W, M>
where
    I: Interface,
    W: EventRaiseAt + Clock + Encoded,
    M: Event,
    M::Payload: Payload<W::Encoding>,
{
    type Error = SinkError;

    fn poll_ready(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<(), SinkError>> {
        self.get_mut().push(cx)
    }

    fn start_send(self: Pin<&mut Self>, item: M::Payload) -> Result<(), SinkError> {
        let this = self.get_mut();
        if this.buffered.is_some() {
            // `poll_ready` was not called, or did not return `Ready`.
            return Err(SinkError::Raise(RaiseError::Busy));
        }
        let mut buffer = <M::Payload as Payload<W::Encoding>>::BUFFER;
        let encoded = Ref::<M::Payload, W::Encoding>::encode(&item, buffer.as_mut())
            .map_err(SinkError::Encode)?;
        this.buffered = Some(encoded.bytes().to_vec());
        Ok(())
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<(), SinkError>> {
        self.get_mut().push(cx)
    }

    fn poll_close(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<(), SinkError>> {
        self.get_mut().push(cx)
    }
}
