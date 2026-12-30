//! Programs and tables foretold bit by bit.
use furl_engine::base::SLACK;
use furl_engine::codec::foretell::{MAX_BLOCK, SIZES, Workspace, decode, encode};
use furl_tests::{Content, Guarded, Kind, Rng, hard_content, or_long};

/// `around`: what lies before and behind the data, which belongs to others. The size of the tables depends on the first byte, so that all of them have their turn.
fn pack(data: &[u8], around: u8, space: &mut Workspace) -> Vec<u8> {
    let (n, tables) = (data.len(), usize::from(data.first().map_or(0, |b| *b)) % SIZES);
    let input = [&[around; 300], data, &[around; SLACK]].concat();
    let mut out = Guarded::new(n, 0);
    let size = unsafe { encode(input[300..].as_ptr(), n, tables, out.mut_ptr(), space) };
    assert!(size == 0 || size < n, "{n} bytes became {size}");
    out.intact("encoder")[..size].to_vec()
}
fn unpack(packed: &[u8], n: usize, space: &mut Workspace) -> Option<Vec<u8>> {
    let (from, mut back) = (Guarded::of(packed, SLACK), Guarded::new(n, 0));
    let good = unsafe { decode(from.ptr(), packed.len(), back.mut_ptr(), n, space) };
    let back = back.intact("decoder");
    good.then(|| back.to_vec())
}
#[track_caller]
fn round_trip(data: &[u8], what: &str, space: &mut Workspace) -> Vec<u8> {
    let packed = pack(data, 0xee, space);
    if !packed.is_empty() {
        let back = unpack(&packed, data.len(), space);
        let same = back.map_or(0, |b| b.iter().zip(data).take_while(|(a, b)| a == b).count());
        assert_eq!(same, data.len(), "{what}: not what it was from there on");
    }
    packed
}
/// Records of a size, with a number that grows, one that is noise, and some that are nearly always the same.
fn records(size: usize, n: usize, rng: &mut Rng) -> Vec<u8> {
    let usual: Vec<u8> = (0..size).map(|_| rng.number() as u8).collect();
    let mut out = Vec::with_capacity(n + size);
    let mut count = 0u8;
    while out.len() < n {
        for (k, b) in usual.iter().enumerate() {
            out.push(match k % 4 {
                0 => count,
                1 if rng.one_in(2) => rng.number() as u8,
                _ => *b,
            });
        }
        count = count.wrapping_add(rng.below(3) as u8);
    }
    out.truncate(n);
    out
}

#[test]
fn all_sizes() {
    let (mut content, mut rng) = (Content::new("foretold sizes"), Rng::new("foretold sizes"));
    let mut space = Workspace::default();
    let sizes = (0..=20).chain((21..600).step_by(or_long(29, 1)));
    for n in sizes {
        for kind in Kind::ALL {
            round_trip(&content.make(kind, n), &format!("{kind:?}"), &mut space);
        }
        round_trip(&hard_content(n, &mut rng), "hard", &mut space);
    }
    for i in 0..or_long(20, 2000) {
        let most = if i % 10 == 9 { 1_500_000 } else { 100_000 };
        let n = if i == 0 { MAX_BLOCK } else { 1 + rng.below(most) };
        let data = if i % 2 == 0 { content.any(n) } else { hard_content(n, &mut rng) };
        round_trip(&data, "any", &mut space);
    }
}

/// Every size that a record can have, also changing in the middle of a stretch, from the first byte on. What stands above in the record before is known, but not
/// what lies before the block, and with two bytes to a record not what stands above the next one.
#[test]
fn records_of_all_sizes() {
    let mut rng = Rng::new("records");
    let mut space = Workspace::default();
    for size in 1..=70 {
        let data = records(size, 20_000, &mut rng);
        let packed = round_trip(&data, &format!("{size} bytes to a record"), &mut space);
        assert!(packed.len() * 10 < data.len() * 7, "{size} bytes to a record: {} of {}", packed.len(), data.len());
    }
    for _ in 0..or_long(30, 800) {
        let mut data = Vec::new();
        while data.len() < 60_000 {
            let (size, n) = (1 + rng.below(66), 1 + rng.below(12_000));
            data.extend(records(size, n, &mut rng));
        }
        round_trip(&data, "records that change", &mut space);
    }
}

/// Instructions of four bytes whose last one says what the others are about: from the end to the start they get smaller. And what is said first is better left as it is. In
/// both cases also for blocks that are too large to try both ways in full.
#[test]
fn both_directions() {
    let mut rng = Rng::new("directions");
    let mut space = Workspace::default();
    for n in [40_000, 400_000] {
        let mut data = Vec::new();
        while data.len() < n {
            let what = rng.below(12) as u8;
            // each kind has numbers of its own
            let few = |rng: &mut Rng| what * 20 + rng.below(3) as u8;
            data.extend([few(&mut rng), few(&mut rng) ^ 0x55, few(&mut rng) ^ 0xaa, 0xe0 | what]);
        }
        let first = |packed: &[u8]| packed[0] & 4 != 0;
        assert!(first(&round_trip(&data, "the last one says it", &mut space)), "{n} bytes: forward");
        data.reverse();
        assert!(!first(&round_trip(&data, "the first one says it", &mut space)), "{n} bytes: backward");
    }
}

/// Matches of all lengths that end anywhere, and that go on behind a byte that is another one.
#[test]
fn matches_that_go_on() {
    let (mut content, mut rng) = (Content::new("forgiven"), Rng::new("forgiven"));
    let mut space = Workspace::default();
    for _ in 0..or_long(40, 1500) {
        let some = content.make(*rng.pick(&[Kind::Program, Kind::Table, Kind::Random]), 20_000);
        let mut data = some[..5000].to_vec();
        while data.len() < 60_000 {
            let n = *rng.pick(&[1, 2, 5, 8, 15, 16, 17, 31, 32, 33, 63, 64, 65, 79, 80, 200, 3000]) + rng.below(3);
            let from = rng.below(data.len());
            for i in from..from + n {
                let b = data[i];
                data.push(if rng.one_in(40) { b ^ 1 << rng.below(8) } else { b });
            }
            if rng.one_in(3) {
                data.extend_from_slice(&some[n..n + rng.below(20)]);
            }
        }
        round_trip(&data, "matches", &mut space);
    }
}

/// Nothing but the data may decide what comes out: neither what a workspace was used for before nor what lies around the data. Other threads
/// write there at the same time.
#[test]
fn always_the_same() {
    let (mut content, mut rng) = (Content::new("same bits"), Rng::new("same bits"));
    let mut used = Workspace::default();
    for i in 0..or_long(12, 300) {
        let (n, other) = (1 + rng.below(200_000), 1 + rng.below(200_000));
        let data = if i % 2 == 0 { content.any(n) } else { records(2 + rng.below(63), n, &mut rng) };
        let first = pack(&data, 0, &mut Workspace::default());
        pack(&content.any(other), 0x11, &mut used);
        assert!(pack(&data, rng.number() as u8, &mut used) == first, "{n} bytes");
        assert!(first.is_empty() || unpack(&first, n, &mut used).is_some_and(|b| b == data), "{n} bytes");
    }
}

/// What does not shrink is not coded, and input that is not what it was does no harm.
#[test]
fn damaged_input() {
    let (mut content, mut rng) = (Content::new("damaged bits"), Rng::new("damaged bits"));
    let mut space = Workspace::default();
    assert!(pack(&content.make(Kind::Random, 100_000), 0, &mut space).is_empty());
    for i in 0..or_long(120, 6000) {
        let n = 1 + rng.below(if i % 20 == 0 { 300_000 } else { 20_000 });
        let packed = pack(&content.any(n), 0, &mut space);
        if packed.is_empty() {
            continue;
        }
        let mut bad = packed.clone();
        match rng.below(5) {
            0 => bad.truncate(rng.below(bad.len())),
            1 => (0..8).for_each(|_| bad[rng.below(packed.len())] = rng.number() as u8),
            2 => bad.iter_mut().skip(rng.below(packed.len())).take(40).for_each(|b| *b = 0xff),
            3 => bad[rng.below(packed.len().min(7))] = rng.number() as u8, // tables and periods
            _ => bad.extend_from_slice(&[0; 5]),
        }
        let size = if rng.one_in(3) { rng.below(2 * n + 1).min(MAX_BLOCK) } else { n };
        let _ = unpack(&bad, size, &mut space);
        // nobody may take a stream with something behind it for a complete one
        assert!(bad.len() <= packed.len() || unpack(&bad, n, &mut space).is_none());
    }
}

/// Archives have such blocks in them: they can be read for ever. Furl 1.6.0 has made the first ones, so nobody writes this file anew.
#[test]
fn frozen_records() {
    // by whole numbers alone: tables with records of several sizes, something like instructions, long repeats, and bytes that nobody can foretell
    let mut rng = Rng::from(17);
    let mut data = Vec::new();
    for round in 0..60 {
        match round % 4 {
            0 => data.extend(records(*rng.clone().pick(&[2, 3, 8, 12, 24, 64]), 5000, &mut rng)),
            1 => {
                for _ in 0..700 {
                    let what = *rng.pick(&[0x8b, 0x89, 0xe8, 0x0f, 0x48, 0xff]);
                    data.extend_from_slice(&[0x48, what, 0x40 | rng.below(12) as u8, rng.below(16) as u8 * 8]);
                }
            }
            2 => data.extend((0..300).map(|_| rng.number() as u8)),
            _ => {
                let from = rng.below(data.len());
                let some = data[from..data.len().min(from + 4000)].to_vec();
                data.extend(some.iter().map(|b| if rng.one_in(90) { b ^ 4 } else { *b }));
            }
        }
    }
    let mut space = Workspace::default();
    let file = "tests/codecs/frozen-foretold.bin";
    let packed = pack(&data, 0xee, &mut space);
    if std::env::var("FURL_FREEZE").is_ok() {
        std::fs::write(file, &packed).unwrap();
    }
    let frozen = std::fs::read(file).unwrap();
    assert!(unpack(&frozen, data.len(), &mut space).is_some_and(|b| b == data));
    assert!(packed == frozen, "something else comes out now");
    assert!(packed.len() * 5 < data.len() * 2, "{} of {} bytes", packed.len(), data.len());
}
/// The same for tables of all sizes, from the beginning to the end and the other way around: every one of them is another path through the reader.
#[test]
fn frozen_in_all_ways() {
    let mut rng = Rng::from(29);
    let mut space = Workspace::default();
    let (file, mut frozen) = ("tests/codecs/frozen-foretold-ways.bin", Vec::new());
    let mut all = Vec::new();
    for way in 0..2 * SIZES {
        // as in `both_directions`; the first byte says how large the tables are
        let mut data = Vec::new();
        while data.len() < 24_000 {
            let what = rng.below(12) as u8;
            let few = |rng: &mut Rng| what * 20 + rng.below(3) as u8;
            data.extend([few(&mut rng), few(&mut rng) ^ 0x55, few(&mut rng) ^ 0xaa, 0xe0 | what]);
        }
        if way >= SIZES {
            data.reverse();
        }
        data[0] = (way % SIZES) as u8;
        let packed = pack(&data, 0, &mut space);
        let backward = if way < SIZES { 4 } else { 0 };
        assert_eq!(packed[0], (way % SIZES) as u8 | backward);
        frozen.extend((packed.len() as u32).to_le_bytes());
        frozen.extend(packed);
        all.push(data);
    }
    if std::env::var("FURL_FREEZE").is_ok() {
        std::fs::write(file, &frozen).unwrap();
    }
    let there = std::fs::read(file).unwrap();
    let mut rest = &there[..];
    for data in &all {
        let (size, more) = rest.split_at(4);
        let (packed, more) = more.split_at(u32::from_le_bytes(size.try_into().unwrap()) as usize);
        rest = more;
        assert!(unpack(packed, data.len(), &mut space).is_some_and(|b| b == *data), "{}", packed[0]);
    }
    assert!(there == frozen, "something else comes out now");
}
