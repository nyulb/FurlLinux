//! Tables of numbers, column by column.
use furl_engine::base::SLACK;
use furl_engine::codec::columns::{Field, Kind as Of, Layout, MAX_BLOCK, Unit, Way, Workspace, decode, encode, find};
use furl_tests::{Content, Guarded, Kind, Rng, any_layout, hard_content, or_long};

fn pack(data: &[u8], layout: &Layout, space: &mut Workspace) -> Option<Vec<u8>> {
    // nobody has to look behind the data for that
    let from = Guarded::of(data, 0);
    let out = unsafe { encode(from.bytes(), layout, space) }?;
    assert!(out.len() <= data.len(), "{} bytes became {}", data.len(), out.len());
    Some(out)
}
fn unpack(packed: &[u8], n: usize, space: &mut Workspace) -> Option<Vec<u8>> {
    let (from, mut back) = (Guarded::of(packed, SLACK), Guarded::new(n, 0));
    let to = unsafe { core::slice::from_raw_parts_mut(back.mut_ptr(), n) };
    let good = unsafe { decode(from.bytes(), to, space) };
    let back = back.intact("decoder");
    good.then(|| back.to_vec())
}
/// Returns what it takes, or None if that is not less.
#[track_caller]
fn round_trip(data: &[u8], layout: &Layout, space: &mut Workspace) -> Option<usize> {
    let packed = pack(data, layout, space)?;
    let back = unpack(&packed, data.len(), space);
    assert!(back.is_some_and(|b| b == data), "{} bytes as {layout:?}", data.len());
    Some(packed.len())
}
/// What the search says about data of which it sees everything.
fn found(data: &[u8], space: &mut Workspace) -> Option<Layout> {
    let from = Guarded::of(data, SLACK);
    let copy = |at: usize, to: &mut [u8]| to.copy_from_slice(&data[at..at + to.len()]);
    Some(unsafe { find(from.bytes(), data.len(), &copy, space) }?.0)
}

/// Whatever somebody takes for a table comes back, whether it is one or not. Damaged input does no harm.
#[test]
fn anything_as_anything() {
    let (mut content, mut rng, mut space) = (Content::new("columns"), Rng::new("columns"), Workspace::default());
    let mut packed = 0;
    for i in 0..or_long(3000, 60_000) {
        let n = if i < 300 { i } else { rng.size(if i % 50 == 0 { 2_000_000 } else { 60_000 }) };
        let data = match i % 3 {
            0 => hard_content(n, &mut rng),
            1 => content.make(Kind::Readings, n),
            _ => content.any(n),
        };
        let layout = any_layout(&mut rng);
        if round_trip(&data, &layout, &mut space).is_none() {
            continue;
        }
        packed += 1;
        let mut bad = pack(&data, &layout, &mut space).unwrap();
        for _ in 0..1 + rng.below(4) {
            let at = rng.below(bad.len());
            match rng.below(3) {
                0 => bad[at] = rng.number() as u8,
                1 => bad[at] ^= 1 << rng.below(8),
                _ => bad.truncate(at + 1),
            }
        }
        let n = if rng.one_in(3) { rng.below(2 * n + 1) } else { n };
        unpack(&bad, n, &mut space);
    }
    assert!(packed > 500, "only {packed} got any smaller");
    // none of these has any record
    for n in 0..3 {
        let layout = Layout { skip: n, fields: vec![Field { width: 4, big: false, kind: Of::Whole(Way::Last) }] };
        assert!(pack(&[1, 2, 3][..n], &layout, &mut space).is_none());
    }
    let long = vec![5; MAX_BLOCK + 1];
    assert!(pack(&long, &any_layout(&mut rng), &mut space).is_none(), "more than a block may have");
}

/// Numbers that hardly any calculation brings about, in columns whose others all fit.
#[test]
fn odd_numbers() {
    let mut space = Workspace::default();
    let odd = [
        0x7ff8_0000_0000_0000, // no number, in its usual form and with a message in it
        0x7ff0_0000_dead_beef,
        0xfff8_0000_0000_0001,
        0x7ff0_0000_0000_0000, // infinite
        0xfff0_0000_0000_0000,
        0x8000_0000_0000_0000, // zero with a minus
        0,
        1, // the smallest there are
        0x8000_0000_0000_0001,
        0x000f_ffff_ffff_ffff,
        0x7fef_ffff_ffff_ffff, // and the largest
        0xffef_ffff_ffff_ffff,
    ];
    let narrow = |x: u64| (x >> 32) as u32 | x as u32;
    for way in [Way::Itself, Way::Last, Way::Trend, Way::Mean] {
        for unit in [Unit::Over(10.0), Unit::Times(0.1), Unit::Times(1e-12), Unit::Times(1e12)] {
            for big in [false, true] {
                let value = |i: usize| (i % 37) as f64 / 10.0 - 1.5;
                let bits = |i: usize| if i % 7 == 3 { odd[i / 7 % odd.len()] } else { value(i).to_bits() };
                let long = (0..3000).flat_map(|i| if big { bits(i).to_be_bytes() } else { bits(i).to_le_bytes() });
                let bits = |i: usize| match i % 7 {
                    3 => narrow(odd[i / 7 % odd.len()]),
                    _ => (value(i) as f32).to_bits(),
                };
                let short = (0..3000).flat_map(|i| if big { bits(i).to_be_bytes() } else { bits(i).to_le_bytes() });
                for (width, data) in [(8, long.collect::<Vec<u8>>()), (4, short.collect())] {
                    let kind = Of::Float(unit, way);
                    let layout = Layout { skip: 0, fields: vec![Field { width, big, kind }] };
                    round_trip(&data, &layout, &mut space);
                }
            }
        }
    }
}

/// The search finds records, wherever they begin, and the units of their numbers: rounded ones, and those that somebody has converted.
#[test]
fn hidden_units() {
    let (mut rng, mut space) = (Rng::new("units"), Workspace::default());
    let radians = core::f64::consts::PI / 64_800_000.0;
    let (mut now, mut angle) = ([1_700_000_000_000i64, 481_000_000, 5200], 0);
    let mut data = vec![7; 21];
    for _ in 0..30_000 {
        let mut step = |most: usize| rng.below(2 * most + 1) as i64 - most as i64;
        now = [now[0] + 1000 + step(10), now[1] + step(300), now[2] + step(3)];
        angle = 40_000_000 + step(20_000_000);
        data.extend(now[0].to_le_bytes());
        data.extend((now[1] as f64 / 1e7).to_le_bytes());
        data.extend((now[2] as f32 / 10.0).to_le_bytes());
        data.extend((angle as f64 * radians).to_be_bytes());
    }
    data.extend([9; 5]);
    assert_ne!(angle, 0);
    let layout = found(&data, &mut space).expect("nobody finds it");
    assert_eq!(layout.record(), 28, "{layout:?}");
    let has = |wanted: &dyn Fn(&Field) -> bool| assert!(layout.fields.iter().any(wanted), "{layout:?}");
    has(&|f| f.width == 8 && f.kind == Of::Float(Unit::Over(1e7), Way::Last));
    has(&|f| f.width == 4 && f.kind == Of::Float(Unit::Over(10.0), Way::Last));
    has(&|f| f.big && matches!(f.kind, Of::Float(Unit::Times(x), _) if (x / radians - 1.0).abs() < 1e-12));
    // 5, 9, 3 and 25 bits by theory
    let size = round_trip(&data, &layout, &mut space).unwrap();
    assert!(size < 30_000 * 50 / 8, "{size} bytes");
}

/// Tables of all kinds are found, and hardly anything else is.
#[test]
fn what_is_a_table() {
    let (mut content, mut space) = (Content::new("tables"), Workspace::default());
    let mut rounds = |kind: Kind| -> (usize, usize) {
        let (mut tables, mut smaller) = (0, 0);
        for _ in 0..or_long(20, 300) {
            let data = content.make(kind, 300_000);
            if let Some(layout) = found(&data, &mut space) {
                tables += 1;
                smaller += usize::from(round_trip(&data, &layout, &mut space).is_some_and(|n| n < 270_000));
            }
        }
        (tables, smaller)
    };
    let (tables, smaller) = rounds(Kind::Readings);
    assert!(tables * 3 > or_long(20, 300) * 2, "only {tables} tables");
    assert!(smaller * 10 >= tables * 9, "{smaller} of {tables} get any smaller");
    for kind in [Kind::Random, Kind::Text, Kind::Code, Kind::Dense, Kind::Photos, Kind::Zeros] {
        assert_eq!(rounds(kind).0, 0, "{kind:?}");
    }
    // some packers leave a table as it is: then it is one, also in there
    let (tables, smaller) = rounds(Kind::Packed);
    assert!(tables == smaller && tables <= or_long(3, 45), "{smaller} of {tables} get any smaller");
}

/// Archives have such blocks in them: they can be read for ever. Furl 1.6.0 has made the first ones, so nobody writes this file anew.
#[test]
fn frozen_columns() {
    let mut space = Workspace::default();
    let file = "tests/codecs/frozen-columns.bin";
    let ways = [Way::Itself, Way::Last, Way::Trend, Way::Mean];
    // by whole numbers alone
    let mut rng = Rng::from(12);
    let mut kinds: Vec<(Layout, Vec<u8>)> = Vec::new();
    for (i, way) in ways.into_iter().enumerate() {
        let number = |width, big| Field { width, big, kind: Of::Whole(way) };
        let float = |width, big, unit| Field { width, big, kind: Of::Float(unit, way) };
        let bytes = |width, beside| Field { width, big: false, kind: Of::Bytes { beside } };
        let same = Field { width: 1, big: false, kind: Of::Same(9) };
        let fields = match i % 2 {
            0 => vec![
                number(2, true),
                float(8, false, Unit::Over(100.0)),
                bytes(4, false),
                float(4, true, Unit::Times(0.25)),
                same,
            ],
            _ => vec![
                number(8, false),
                bytes(1, false),
                bytes(2, true),
                float(4, false, Unit::Over(1000.0)),
                number(4, true),
            ],
        };
        let (mut data, mut now) = (vec![1, 2, 3], 1000i64);
        for row in 0..1500u32 {
            now += rng.below(201) as i64 - 100 + if row % 400 == 399 { 1 << 40 } else { 0 };
            for f in &fields {
                let bits = match (f.kind, f.width) {
                    (Of::Same(x), _) => x.into(),
                    (Of::Bytes { .. }, _) => (row / 3 * 77 + rng.below(4) as u32) as u64,
                    (Of::Float(Unit::Over(x), _), 8) => (now as f64 / x).to_bits(),
                    (Of::Float(Unit::Over(x), _), _) => ((now & 0xffff) as f32 / x as f32).to_bits().into(),
                    (Of::Float(..), _) => ((now & 0xffff) as f32 / -4.0).to_bits().into(),
                    _ => now as u64,
                };
                let all = bits.to_le_bytes();
                let mut some = all[..f.width.into()].to_vec();
                if f.big {
                    some.reverse();
                }
                data.extend(some);
            }
        }
        data.extend([4, 5]);
        kinds.push((Layout { skip: 3, fields }, data));
    }
    if std::env::var("FURL_FREEZE").is_ok() {
        let mut all = Vec::new();
        for (layout, data) in &kinds {
            let packed = pack(data, layout, &mut space).unwrap();
            all.extend((packed.len() as u32).to_le_bytes());
            all.extend(packed);
        }
        std::fs::write(file, all).unwrap();
    }
    let all = std::fs::read(file).unwrap();
    let mut rest = &all[..];
    for (layout, data) in &kinds {
        let (size, more) = rest.split_at(4);
        let (packed, more) = more.split_at(u32::from_le_bytes(size.try_into().unwrap()) as usize);
        rest = more;
        assert!(unpack(packed, data.len(), &mut space).is_some_and(|b| b == *data), "{layout:?}");
        assert!(pack(data, layout, &mut space).unwrap() == packed, "something else comes out now: {layout:?}");
    }
    assert!(rest.is_empty());
}
