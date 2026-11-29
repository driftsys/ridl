//! The blocking timer and the thread shortcut, in real time with short bounds.

use std::{vec, vec::Vec};

use crate::plan::Micros;
use crate::TimedExt;
use ridl_loopback::Loopback;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, Ordinal, Timing, TimingMode,
};
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::port::{SignalReader, SignalWriter, WriteError};
use ridl_rt::sample::{Duration, Provenance};

const CAT: CatalogRef = CatalogRef {
    name: "blocking-test",
    hash: CatalogHash([4; 32]),
};

const NO: InterfaceNo = InterfaceNo(1);
/// `signal a @[20ms..200ms]`
const A: Ordinal = Ordinal(1);
struct Sig;

const fn member(ordinal: Ordinal, kind: Kind, min: i64, max: Option<i64>) -> Member {
    Member {
        ordinal,
        kind,
        name: "m",
        timing: Some(Timing {
            mode: TimingMode::Range,
            min: Some(Duration(min)),
            max: match max {
                Some(max) => Some(Duration(max)),
                None => None,
            },
        }),
        payloads: &[],
        streams: &[],
    }
}

impl Interface for Sig {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Sig";
    const MEMBERS: &'static [Member] = &[member(A, Kind::Signal, 20_000, Some(200_000))];
}

fn read(lb: &Loopback<FlatBuffers>) -> (Option<Vec<u8>>, u64) {
    let mut out = [0u8; 16];
    let sample = lb.reader().read(NO, A, &mut out).expect("a read");
    let bytes = match sample.provenance {
        Provenance::Init => None,
        _ => Some(out[..sample.len].to_vec()),
    };
    (bytes, sample.envelope.seq)
}

#[test]
fn stopped_timer_sends_nothing_and_reports_nothing() {
    let lb = Loopback::new(CAT);
    let (mut port, timer) = lb.attach().timed::<Sig>().expect("a valid timing");
    port.set_now(Micros(0));
    port.set(NO, A, &[1]).unwrap();
    port.commit();
    port.set(NO, A, &[2]).unwrap();
    port.commit(); // held until 20 ms
                   // The timer never started and a deadline is 1 s overdue: guard 3 trips.
    port.set_now(Micros(1_100_000));
    assert_eq!(port.set(NO, A, &[3]), Err(WriteError::Detached));
    drop(port);
    let report = timer.run_blocking();
    assert_eq!(read(&lb).0, Some(vec![1]), "a stopped timer sends nothing");
    assert_eq!(report, crate::DrainReport::default());
}
