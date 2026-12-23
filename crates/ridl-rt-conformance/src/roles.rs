//! One participant with both roles on an interface: it sends and it receives
//! through the same runtime value.

use ridl_rt::contract::Ordinal;
use ridl_rt::port::{Caller, EventSink, EventSource, Handler, SignalReader, SignalWriter};
use ridl_rt::sample::Provenance;

use crate::{runtime, Factory, IFACE, ORD, OTHER};

/// The command of the interface. Its signal is [`ORD`] and its event is
/// [`OTHER`], because the members of an interface have distinct ordinals.
const COMMAND: Ordinal = Ordinal(3);

/// A participant that provides an interface and requires it receives what it
/// provides: it reads the signal it publishes, its event source delivers the
/// event it raises, and its handler is presented the command it sends, whose
/// acknowledgment it then reads.
///
/// A system declares this with a component that requires an interface listed
/// by a service it offers. The participant here is the one value
/// [`Factory::runtime`] returns, which implements the ports of both sides. No
/// second participant takes part.
pub fn one_participant_receives_what_it_provides<F: Factory>() {
    let mut rt = runtime::<F>();
    let mut out = [0u8; 8];

    rt.set(IFACE, ORD, &[1, 2]).expect("set");
    rt.commit();
    let sample = rt.read(IFACE, ORD, &mut out).expect("read");
    assert_eq!(
        (sample.provenance, &out[..sample.len]),
        (Provenance::Live, &[1, 2][..]),
        "a participant reads the signal it publishes"
    );

    rt.subscribe(IFACE, &[OTHER]).expect("subscribe");
    rt.raise(IFACE, OTHER, &[3, 4], None).expect("raise");
    let occurrence = rt
        .next(&mut out)
        .expect("next")
        .expect("a participant receives the event it raises");
    assert_eq!((occurrence.iface, occurrence.ord), (IFACE, OTHER));
    assert_eq!(&out[..occurrence.len], &[3, 4]);

    rt.serve(IFACE, &[COMMAND]).expect("serve");
    let correlation = rt
        .command(IFACE, COMMAND, &[5, 6], None)
        .expect("command sent");
    assert_eq!(rt.ack(correlation), None, "not yet settled");
    let claim = rt
        .next_claim(&mut out)
        .expect("next_claim")
        .expect("a participant is presented the command it sends");
    assert_eq!((claim.iface, claim.ord), (IFACE, COMMAND));
    assert_eq!(&out[..claim.len], &[5, 6]);
    rt.settle(claim.id, Ok(&[])).expect("settle");
    assert_eq!(rt.ack(correlation), Some(Ok(())));
}
