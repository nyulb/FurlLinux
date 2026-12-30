//! Text foretold byte by byte, by a dozen contexts at once.
//!
//! That makes source code and everything else with a structure 14 to 25 % smaller than LZ does, but takes as long to unpack as to pack, a
//! hundred nanoseconds for a byte, so it is for the best level alone. Blocks know nothing of each other.
mod model;
mod tables;

use model::Memory;

use super::segments;
use crate::base::Buffer;
use crate::base::heap;

/// Matches know their place by its lower bits.
pub const MAX_BLOCK: usize = 4 << 20;

/// Scratch memory, reusable between calls.
#[derive(Default)]
pub struct Workspace {
    memory: Buffer<Memory>,
    space: segments::Space,
}

/// Codes n bytes and returns how many that takes, or 0 if it is not less.
///
/// # Safety
/// `text` can be read SLACK bytes past its end, and `out` has n bytes.
pub unsafe fn encode(text: *const u8, n: usize, out: *mut u8, ws: &mut Workspace) -> usize {
    assert!(n <= MAX_BLOCK);
    if n == 0 {
        return 0;
    }
    let memory = &mut ws.memory;
    // nobody writes to the text in this direction
    segments::encode(n, out, n - 1, &mut ws.space, |io| model::run(io, Memory::new(memory), text.cast_mut(), n, n))
}

/// Restores the first `wanted` of n bytes and writes nothing past the end. False when the input is damaged. `ready(size)`: so much is complete, and
/// nobody writes there any more.
///
/// # Safety
/// `input` can be read SLACK bytes past its end, and `out` has n bytes, with SLACK more that can be read.
pub unsafe fn decode(
    input: *const u8, size: usize, out: *mut u8, n: usize, wanted: usize, ws: &mut Workspace,
    ready: &mut dyn FnMut(usize),
) -> bool {
    if n == 0 || n > MAX_BLOCK || wanted > n {
        return n == 0 && size == 0;
    }
    segments::decode(input, size, wanted == n, ready, |io| model::run(io, Memory::new(&mut ws.memory), out, n, wanted))
}

/// Stretches of text whose costs are counted together.
pub const STEP: usize = 16 << 10;
/// How long it is going to take to code or restore a text up to the end of each step. A byte that contexts do not foretell takes as long as 15 others.
/// Which ones these are shows a table that knows what has come after the last four bytes: usual text costs 6 to 7 for a byte.
pub fn costs(text: &[u8]) -> Vec<u64> {
    const BITS: u32 = 16;
    let mut after = Buffer::<u8>::with_size(1 << BITS);
    after.fill_with_zeros();
    let after = after.as_chunks_mut::<{ 1 << BITS }>().0;
    let after = &mut after[0];
    let (mut last, mut sum) = (0u32, 0);
    let steps = text.chunks(STEP).map(|step| {
        let mut missed = 0;
        for &c in step {
            let place = &mut after[(last.wrapping_mul(0x85EB_CA6D) >> (32 - BITS)) as usize];
            missed += u64::from(*place != c);
            *place = c;
            last = last << 8 | u32::from(c);
        }
        sum += step.len() as u64 + 15 * missed;
        sum
    });
    heap::gather(steps)
}
