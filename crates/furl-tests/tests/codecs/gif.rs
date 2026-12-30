//! Pictures of GIF files that are taken apart and made again, bit for bit.
use furl_engine::codec::replay::gif::{follow, note, unpack};
use furl_engine::codec::replay::{Unit, play};
use furl_tests::{Content, GifPacker, Rng, any_dots, or_long};

/// Takes a picture apart and puts it together again. Returns its notes, if there are any. `ends`: whether it says where. If not, nobody can tell bits that are left
/// over from another string.
#[track_caller]
fn check(dots: &[u8], packed: &[u8], ends: bool, what: &str) -> Option<Vec<u8>> {
    let mut data = packed.to_vec();
    data.extend(b"what follows does not matter");
    let size = packed.len() as u64 - 1;
    let u = follow(&data, size, u64::MAX).unwrap_or_else(|| panic!("{what}: no picture"));
    assert_eq!((u.begin, u.end, u.at, u.last), (8, 8 * (size + 1), 0, true), "{what}");
    let n = u.size as usize;
    assert!(n == dots.len() || !ends && n > dots.len(), "{what}: {n} dots");
    assert!(follow(&data, size, u.size - 1).is_none(), "{what}: more than there may be");
    let mut same = vec![1; n];
    assert!(unpack(&data, &u, &mut same) && same[..dots.len()] == *dots, "{what}: other dots");
    let dots = same.clone();
    same.fill(1);
    let notes = note(&data, &u, &mut same)?;
    assert!(same == dots, "{what}: other dots with the notes");
    let mut again = vec![1; size as usize];
    assert!(play(&notes, &dots, 0, &mut again) && again == packed[1..], "{what}: other bytes");
    Some(notes)
}

#[test]
fn every_usual_packer() {
    let mut c = Content::new("gif");
    for depth in 2..=8 {
        for less in 0..4 {
            for size in [1, 2, 3, 10, 700, 5000, 60_000, or_long(150_000, 1_000_000)] {
                let dots = any_dots(&mut c, size, depth);
                let mut p = GifPacker::usual(depth);
                p.every -= less;
                p.block -= less;
                let what = format!("{size} dots of {depth} bits, {less} less");
                let packed = p.pack(&dots, &mut c.rng);
                match check(&dots, &packed, true, &what) {
                    Some(notes) => assert!(notes.len() < 10, "{what}: notes of {} bytes", notes.len()),
                    None => assert!(packed.len() < 40, "{what}: stays closed"),
                }
            }
        }
    }
}

/// The sizes where codes get wider, tables are full, and bytes and blocks end, one after the other.
#[test]
fn every_size() {
    let mut rng = Rng::new("sizes of pictures");
    // with seven bits the code for the end takes a byte more if it is as wide as it has to be, with the others a bit that is zero anyway
    for depth in 2..=8 {
        let clear = 1 << depth;
        // every dot is new to the one before, so there are as many codes as dots, nearly
        let dots: Vec<u8> = (0..9000).map(|_| rng.below(clear) as u8).collect();
        for around in [1, clear, 3 * clear, 512, 1024, 2048, 4096 - clear, 4096, 8192 - 2 * clear] {
            for size in around.saturating_sub(12).max(1)..around + 12 {
                for (every, ends) in [(4094 - clear, true), (0, true), (4094 - clear, false)] {
                    let p = GifPacker { every, ends, ..GifPacker::usual(depth) };
                    let packed = p.pack(&dots[..size], &mut rng);
                    let what = format!("{size} dots of {depth} bits, {every}, {ends}");
                    let notes = check(&dots[..size], &packed, ends, &what);
                    // what is left of the last byte can look like another code, if they are short, and that one does not follow from the dots
                    let may_stay_closed = packed.len() < 40 || !ends && depth < 7;
                    assert!(notes.is_some() || may_stay_closed, "{what}: stays closed");
                }
            }
        }
    }
}

#[test]
fn any_packer() {
    let mut c = Content::new("any gif");
    let (mut open, mut closed, mut before) = (0, 0, 0);
    for i in 0..or_long(500, 20_000) {
        let mut p = GifPacker::any(&mut c.rng);
        p.short = c.rng.one_in(5).then(|| 2 + c.rng.size(500));
        let size = 200 + c.rng.size(100_000);
        let dots = any_dots(&mut c, size, p.depth);
        let packed = p.pack(&dots, &mut c.rng);
        let what = format!("round {i}: {p:?}");
        match check(&dots, &packed, p.ends, &what) {
            Some(_) => open += 1,
            None => closed += 1,
        }
        // whatever is odd but follows from the dots
        assert!(
            open + closed == i + 1 && (p.short.is_some() || !p.ends || packed.len() < 100 || open > before),
            "{what}"
        );
        before = open;
    }
    assert!(open > 2 * closed && closed > 0, "{open} pictures are opened, {closed} stay closed");
}

/// A table that is full learns nothing more, however often the same dots come.
#[test]
fn full_tables() {
    let mut rng = Rng::new("full tables");
    for depth in [4, 8] {
        let some: Vec<u8> = (0..30_000).map(|_| rng.below(1 << depth) as u8).collect();
        let packer = GifPacker { every: 0, ..GifPacker::usual(depth) };
        // so many dots until it is full, more or less
        let full =
            (1000..some.len()).step_by(50).find(|n| packer.pack(&some[..*n], &mut rng).len() > 6200 - 2 * (1 << depth));
        let full = full.unwrap();
        for around in [100, 700] {
            let again = some[full - around..full + around].repeat(6);
            let dots = [&some[..full + around], &again].concat();
            let packed = packer.pack(&dots, &mut rng);
            assert!(check(&dots, &packed, true, &format!("{depth} bits, {around} dots again")).is_some());
        }
    }
}

/// Dots that somebody has chosen so that all strings want the same places in the engine's table: every one of them would take thousands of tries. Such a picture
/// stays closed, or an archive full of them could keep whoever opens it busy for hours.
#[test]
fn strings_that_get_in_each_others_way() {
    const SLOTS: u32 = 1 << 13;
    let slot = |string: u32, dot: u32| (string << 8 | dot).wrapping_mul(0x9E37_79B1) >> (32 - SLOTS.ilog2());
    let mut known = std::collections::HashSet::new();
    let (mut dots, mut string, mut crowd) = (vec![1u8], 1, 0u32);
    let first = slot(1, 0);
    for next in 0..60_000 {
        // of all dots that would make a new string the one whose place is the furthest from the end of the crowd
        let far = |dot: u32| crowd.saturating_sub(slot(string, dot).wrapping_sub(first) % SLOTS);
        let dot = (0..256).filter(|d| !known.contains(&(string, *d))).max_by_key(|d| far(*d)).unwrap();
        if next < 4096 - 258 {
            known.insert((string, dot));
            crowd += u32::from(next == 0 || far(dot) != 0);
        }
        string = dot;
        dots.push(dot as u8);
    }
    assert!(crowd > 3000, "only {crowd} strings are in each other's way: has the hash changed?");
    let packed = GifPacker { every: 0, ..GifPacker::usual(8) }.pack(&dots, &mut Rng::from(1));
    assert!(check(&dots, &packed, true, "a crowd").is_none(), "nobody has lost his patience");
}

/// Notes that somebody has written by hand: they mean the same for ever.
#[test]
fn what_notes_say() {
    let mut rng = Rng::from(3);
    let dots: Vec<u8> = (0..20_000).map(|i| (i / 7 * i % 13 % 8) as u8).collect();
    let usual = GifPacker::usual(3);
    let every = (usual.every as u8 & 127 | 128, (usual.every >> 7) as u8);
    let changed = |change: &dyn Fn(&mut GifPacker)| {
        let mut p = usual.clone();
        change(&mut p);
        p
    };
    for (notes, packer) in [
        (vec![255, 3, 3, 255, every.0, every.1, 0], usual.clone()),
        (vec![255, 3, 1, 100, every.0, every.1, 0], changed(&|p| (p.ends, p.block) = (false, 100))),
        (vec![255, 3, 2, 1, 0, 0], changed(&|p| (p.begins, p.every, p.block) = (false, 0, 1))),
        (vec![255, 3, 3, 254, 50, 2, 7, 200, 1], changed(&|p| (p.tables, p.every, p.block) = (vec![7, 200], 50, 254))),
        (
            vec![255, 3, 7, 255, 0, 1, 90, 0, 3, 1, 2, 3],
            changed(&|p| (p.tables, p.every, p.behind) = (vec![90], 0, vec![1, 2, 3])),
        ),
    ] {
        let packed = packer.pack(&dots, &mut rng);
        let mut again = vec![0; packed.len() - 1];
        assert!(play(&notes, &dots, 0, &mut again) && again == packed[1..], "{packer:?}");
    }
}

#[test]
fn notes_and_pictures_that_make_no_sense() {
    let mut c = Content::new("bad gif");
    for i in 0..or_long(3000, 60_000) {
        let p = GifPacker::any(&mut c.rng);
        let size = 1 + c.rng.size(5000);
        let dots = any_dots(&mut c, size, p.depth);
        let packed = p.pack(&dots, &mut c.rng);
        let mut spoiled = packed.clone();
        for _ in 0..1 + c.rng.below(3) {
            let at = c.rng.below(spoiled.len());
            spoiled[at] = c.rng.number() as u8;
        }
        let n = spoiled.len() as u64 - 1;
        if let Some(u) = follow(&spoiled, n, 1 << 20) {
            let mut same = vec![0; u.size as usize];
            assert!(unpack(&spoiled, &u, &mut same));
            if let Some(notes) = note(&spoiled, &u, &mut same) {
                let mut again = vec![0; n as usize];
                assert!(play(&notes, &same, 0, &mut again) && again == spoiled[1..], "round {i}");
            }
        }
        let u =
            Unit { begin: 8, end: 8 * packed.len() as u64, size: dots.len() as u64, last: true, ..Default::default() };
        let mut same = vec![0; dots.len()];
        let Some(mut notes) = note(&packed, &u, &mut same) else { continue };
        // other sizes are refused, whatever stands in the notes
        for more in [0, packed.len() / 2, packed.len() - 2, packed.len(), 3 * packed.len()] {
            assert!(!play(&notes, &dots, 0, &mut vec![0; more]), "round {i}: {more} bytes");
        }
        assert!(!play(&notes, &dots, 1, &mut vec![0; packed.len() - 1]), "there is nothing before a picture");
        let longer = [&notes[..], &[0]].concat();
        assert!(!play(&longer, &dots, 0, &mut vec![0; packed.len() - 1]), "round {i}: something is left of the notes");
        if p.depth < 8 {
            let (mut other, at) = (dots.clone(), c.rng.below(dots.len()));
            other[at] = 1 << p.depth;
            assert!(!play(&notes, &other, 0, &mut vec![0; packed.len() - 1]), "round {i}: a dot has too many bits");
        }
        let at = c.rng.below(notes.len());
        notes[at] = c.rng.number() as u8;
        notes.truncate(1 + c.rng.below(notes.len() + 3));
        _ = play(&notes, &dots, 0, &mut vec![0; packed.len() - 1]);
    }
}
