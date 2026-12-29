# The codecs

They know nothing about archives. Encoder and decoder of the adaptive ones share one kernel over a trait with two sides (`Io`, in `exe` `Port`), or at least their models, so
that they cannot drift apart. `cdf.rs` holds the shared models, mixing and the rANS coder. The rules of [the engine](../../CLAUDE.md) go for them as well.

| | for |
|---|---|
| `quick` | everything at `-1`: LZ77 with static Huffman codes |
| `lz` | programs, small text, whatever is full of repeats |
| `text`, `bwt`, `runs` | text: a dictionary of words, the block sort, and the coder behind it |
| `samples` | sound, pictures and measurements without compression |
| `exe` | takes the operands of instructions out of programs |
| `jpeg` | photographs, at `-3` |
| `replay`, `deflate` | streams of DEFLATE in files, which are opened and made again |

## What must never change

Archives of every released version have to open for ever, so what a released decoder expects of its data stays. `released_archives` in `tests/archives.rs` tries some of
each version, and the `frozen_*` tests in `tests/codecs` some data of each codec. If one of them fails, the change is wrong.

- **Whoever changes what a codec expects** does that for the latest `Vintage` (`archive/index.rs`) alone: every group says with which one it was made. Once a released
  version has made archives with that vintage, the next change needs another.
- **`exe`** is frozen: old side streams must decode to the same bytes (`frozen-main.bin`, `frozen-side.bin`). Its detection may change.
- **`replay`:** notes only make sense together with exactly the guesses of `foresight.rs`. Never change what a manner in `MANNERS` does, nor their order (`frozen_notes`). New
  ones come at the end.
- **`samples/learn.rs`** adds up and solves in a fixed order. To add the same numbers in another one gives other weights, and nothing that was packed before can be
  read any more (`frozen_samples`). Any change to the constants there needs a new `Vintage` once a version with them is released.

## How they work, where that is not obvious

**`replay`.** `foresight.rs` does what the packer would have done (`MANNERS`: zlib, zlib-ng, .NET, ...), and the notes only say where that was wrong. For files of
made-up packers in tests there are `Kind::Packed`, `Packer` and `Wrap`.

**`jpeg`.** `jpeg::find` cuts a scan into parts of some rows that can be made again by themselves; each is a piece of the lane for photos. `jpeg::encode` makes every part
again while it codes it, and compares: a block that does not come out the same is stored as it is. `bits.rs` reads and writes the code, `head.rs` has the tables, `scans.rs`
pictures that come in several scans (progressive ones), `model.rs` the kernel. Pictures for tests come from `furl_tests::Camera`.
- A photo is taken only if it can be written in one way: what `Reading` and `BitReader` accept has to be what `Writing` and `BitWriter` make of it. Whoever teaches one of
  them something teaches the other.

**`samples`.** What the head of a WAV or AIFF file says is taken as it is (`archive/sounds.rs`); all other data is looked at by `guess.rs`. Samples of three and four
bytes and floats become numbers of 24 bits with some noise below (`wide.rs`); `Shape::settle` finds out how, and has to see all that is coded with a shape.
`learn.rs` works out by least squares what foretells a sound best.

## After a change

`python tools/lab.py sizes --tests runs,lz2,...` shows within seconds what every set of data gains or loses, to the byte, and `tools/pairs.py` compares the speed of two
builds to half a percent, see [docs/DEVELOPMENT.md](../../../../docs/DEVELOPMENT.md).
