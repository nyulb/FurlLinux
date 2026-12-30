//! Text foretold by many contexts.
use furl_engine::StopToken;
use furl_engine::base::pool::{attempt, works_for};
use furl_engine::base::{Fault, SLACK};
use furl_engine::codec::mix::{MAX_BLOCK, Workspace, decode, encode};
use furl_tests::{Content, Guarded, Kind, Rng, hard_content, or_long};

fn pack(data: &[u8], behind: u8, space: &mut Workspace) -> Vec<u8> {
    let n = data.len();
    let input = [data, &[behind; SLACK]].concat();
    let mut out = Guarded::new(n, 0);
    let size = unsafe { encode(input.as_ptr(), n, out.mut_ptr(), space) };
    assert!(size == 0 || size < n, "{n} bytes became {size}");
    out.intact("encoder")[..size].to_vec()
}
/// The first `wanted` bytes of n.
fn unpack(packed: &[u8], n: usize, wanted: usize, space: &mut Workspace) -> Option<Vec<u8>> {
    let (from, mut back) = (Guarded::of(packed, SLACK), Guarded::new(n, 0));
    let mut done = 0;
    let mut ready = |size| {
        assert!(size >= done && size <= wanted, "{size} bytes after {done} of {wanted}");
        done = size;
    };
    let good = unsafe { decode(from.ptr(), packed.len(), back.mut_ptr(), n, wanted, space, &mut ready) };
    let back = back.intact("decoder");
    good.then(|| back[..wanted].to_vec())
}
#[track_caller]
fn round_trip(data: &[u8], what: &str, rng: &mut Rng, space: &mut Workspace) -> Vec<u8> {
    let (packed, n) = (pack(data, 0xee, space), data.len());
    if !packed.is_empty() {
        assert!(unpack(&packed, n, n, space).is_some_and(|b| b == data), "{what}, {n} bytes");
        if rng.one_in(4) {
            let some = rng.below(n + 1);
            assert!(unpack(&packed, n, some, space).is_some_and(|b| b == data[..some]), "{what}, {some} of {n} bytes");
        }
    }
    packed
}

#[test]
fn all_sizes() {
    let (mut content, mut rng) = (Content::new("mixed sizes"), Rng::new("mixed sizes"));
    let mut space = Workspace::default();
    let sizes = (0..=20).chain((21..600).step_by(or_long(29, 1)));
    for n in sizes {
        for kind in Kind::ALL {
            round_trip(&content.make(kind, n), &format!("{kind:?}"), &mut rng, &mut space);
        }
        round_trip(&hard_content(n, &mut rng), "hard", &mut rng, &mut space);
    }
    for i in 0..or_long(20, 2000) {
        let most = if i % 10 == 9 { 1_500_000 } else { 100_000 };
        let n = if i == 0 { MAX_BLOCK } else { 1 + rng.below(most) };
        let data = if i % 2 == 0 { content.any(n) } else { hard_content(n, &mut rng) };
        round_trip(&data, "any", &mut rng, &mut space);
    }
}

/// Lines of all lengths, and matches of all lengths that end anywhere.
#[test]
fn lines_and_matches() {
    let (mut content, mut rng) = (Content::new("lines"), Rng::new("lines"));
    let mut space = Workspace::default();
    for _ in 0..or_long(40, 1500) {
        let text = content.make(*rng.pick(&[Kind::Text, Kind::Code, Kind::Random]), 20_000);
        let mut data = text[..5000].to_vec();
        while data.len() < 60_000 {
            let n = *rng.pick(&[1, 2, 15, 16, 17, 31, 32, 33, 63, 64, 65, 79, 80, 200, 3000]) + rng.below(3);
            let from = rng.below(data.len());
            for i in from..from + n {
                data.push(data[i]);
            }
            match rng.below(4) {
                0 => data.push(b'\n'),
                1 => data.extend_from_slice(b"\n\n"),
                2 => data.extend_from_slice(&text[n..n + rng.below(20)]),
                _ => (),
            }
        }
        round_trip(&data, "lines", &mut rng, &mut space);
    }
}

/// Nothing but the data may decide what comes out: neither what a workspace was used for before nor what lies behind.
#[test]
fn always_the_same() {
    let (mut content, mut rng) = (Content::new("same mix"), Rng::new("same mix"));
    let mut used = Workspace::default();
    for _ in 0..or_long(8, 300) {
        let (n, other) = (1 + rng.below(200_000), 1 + rng.below(200_000));
        let data = content.any(n);
        let first = pack(&data, 0, &mut Workspace::default());
        pack(&content.any(other), 0x11, &mut used);
        assert!(pack(&data, rng.number() as u8, &mut used) == first, "{n} bytes");
    }
}

/// What does not shrink is not coded, and input that is not what it was does no harm.
#[test]
fn damaged_input() {
    let (mut content, mut rng) = (Content::new("damaged mix"), Rng::new("damaged mix"));
    let mut space = Workspace::default();
    assert!(pack(&content.make(Kind::Random, 100_000), 0, &mut space).is_empty());
    for i in 0..or_long(120, 6000) {
        let n = 1 + rng.below(if i % 20 == 0 { 300_000 } else { 20_000 });
        let packed = pack(&content.any(n), 0, &mut space);
        if packed.is_empty() {
            continue;
        }
        let mut bad = packed.clone();
        match rng.below(4) {
            0 => bad.truncate(rng.below(bad.len())),
            1 => (0..8).for_each(|_| bad[rng.below(packed.len())] = rng.number() as u8),
            2 => bad.iter_mut().skip(rng.below(packed.len())).take(40).for_each(|b| *b = 0xff),
            _ => bad.extend_from_slice(&[0; 5]),
        }
        let size = if rng.one_in(3) { rng.below(2 * n + 1).min(MAX_BLOCK) } else { n };
        let wanted = if rng.one_in(2) { size } else { rng.below(size + 1) };
        let _ = unpack(&bad, size, wanted, &mut space);
        // nobody may take a stream with something behind it for a complete one
        assert!(bad.len() <= packed.len() || unpack(&bad, n, n, &mut space).is_none());
    }
}

/// A block can take half a second, and nobody waits that long for a job to end: in both directions somebody looks after every segment, which is a few hundredths.
#[test]
fn ends_when_it_is_cancelled() {
    let mut space = Workspace::default();
    let text = Content::new("cancelled mix").make(Kind::Code, 2_000_000);
    let packed = pack(&text, 0, &mut space);
    let (from, input) = ([&packed[..], &[0; SLACK]].concat(), [&text[..], &[0; SLACK]].concat());
    let mut out = vec![0; text.len() + SLACK];
    // how often somebody hears that something is ready, if the job is cancelled at the first time or never
    let mut decode_until = |most: usize| {
        let (stop, mut calls) = (StopToken::new(), 0);
        let r = attempt(|| {
            works_for(&stop);
            let mut ready = |_| {
                calls += 1;
                if calls == most {
                    stop.stop();
                }
            };
            let n = text.len();
            assert!(unsafe { decode(from.as_ptr(), packed.len(), out.as_mut_ptr(), n, n, &mut space, &mut ready) });
            Ok(())
        });
        (r.is_ok(), calls)
    };
    let (good, all) = decode_until(usize::MAX);
    assert!(good && all > 5, "{all} segments");
    for most in [1, 2, all] {
        // behind the last one there is nothing to cancel
        assert_eq!(decode_until(most), (most == all, most));
    }
    let stop = StopToken::new();
    stop.stop();
    let r = attempt(|| {
        works_for(&stop);
        Ok(unsafe { encode(input.as_ptr(), text.len(), out.as_mut_ptr(), &mut Workspace::default()) })
    });
    assert!(matches!(r, Err(Fault::Cancelled)));
}

/// Archives have such blocks in them: they can be read for ever. Furl 1.6.0 has made the first ones, so nobody writes this file anew.
#[test]
fn frozen_text() {
    // by whole numbers alone: lines that are like those above, long repeats, and bytes that nobody can foretell
    let mut rng = Rng::from(13);
    let mut text = Vec::new();
    for line in 0..2500u32 {
        let (a, b) = (rng.below(40), rng.below(9));
        match rng.below(12) {
            0..=7 => text.extend(format!("    if (value_{a} == {}) return part[{b}];\n", line * 7 % 100).into_bytes()),
            8 | 9 => text.extend(format!("  \"name {a}\": [{}, {line}],\r\n", rng.below(1000)).into_bytes()),
            10 => text.extend((0..1 + a).map(|_| rng.number() as u8)),
            _ => {
                let from = rng.below(text.len().max(1));
                let some = text[from..text.len().min(from + 40 * b)].to_vec();
                text.extend(some);
            }
        }
    }
    let mut space = Workspace::default();
    let file = "tests/codecs/frozen-mixed.bin";
    let packed = pack(&text, 0xee, &mut space);
    if std::env::var("FURL_FREEZE").is_ok() {
        std::fs::write(file, &packed).unwrap();
    }
    let frozen = std::fs::read(file).unwrap();
    assert!(unpack(&frozen, text.len(), text.len(), &mut space).is_some_and(|b| b == text));
    assert!(packed == frozen, "something else comes out now");
    assert!(packed.len() * 4 < text.len(), "{} of {} bytes", packed.len(), text.len());
}
