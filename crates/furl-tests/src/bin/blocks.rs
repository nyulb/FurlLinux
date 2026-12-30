//! What an archive consists of: how much went which way, and what that left of it. For looking at what the archiver has decided.
//!
//! ```text
//! blocks ARCHIVE... [--each]      --each: every block by itself
//! ```
use std::collections::BTreeMap;
use std::path::Path;

use furl_engine::StopToken;
use furl_engine::archive::container::Container;

fn main() {
    let (each, archives): (Vec<String>, Vec<String>) = std::env::args().skip(1).partition(|a| a == "--each");
    for name in &archives {
        let Ok(archive) = Container::open(Path::new(name), "", &StopToken::new()) else {
            eprintln!("{name} cannot be opened");
            continue;
        };
        let mut all: BTreeMap<String, [u64; 4]> = BTreeMap::new();
        for (i, g) in archive.index.groups.iter().enumerate() {
            let copies: u64 = g.repeats.iter().map(|r| r.size).sum();
            println!(
                "{name}, group {i}: {} bytes, {copies} of them copied from elsewhere in it or from others",
                g.raw_size
            );
            for b in &g.blocks {
                let way = format!("{:?} {:?}", b.lane, b.codec);
                if !each.is_empty() {
                    println!("  {way:20} {:>11} -> {:>10}, {} pieces", b.content(), b.size, b.pieces.len());
                }
                let x = all.entry(way).or_default();
                *x = [x[0] + 1, x[1] + b.pieces.len() as u64, x[2] + b.content(), x[3] + u64::from(b.size)];
            }
        }
        for (way, [blocks, pieces, content, size]) in all {
            let left = 100.0 * size as f64 / content.max(1) as f64;
            println!("  {way:20} {blocks:5} blocks {pieces:6} pieces {content:>12} -> {size:>11}  {left:6.2} %");
        }
    }
}
