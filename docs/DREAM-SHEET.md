# Furl compression dream sheet

**Can we get close to paq8px sizes while packing and unpacking at hundreds of MB/s, with less memory than Furl uses today?**

Start by tracking how long Furl holds matches while packing and borrowed bytes while unpacking. Both may let us save memory without changing a single archive byte.
Then try to make a whole column of numbers cheap enough to skip the match search altogether.

## What we would like to see

These are stretch goals for the experiments together, relative to the same level on an unchanged build of `dev`. The [published benchmarks](BENCHMARKS.md) give historical context.
Measure peak RAM separately for packing and unpacking. Keep packing and unpacking at least as fast as before.

| Level | Smaller archives | Less peak RAM | What to protect |
|---|---:|---:|---|
| Fast `-1` | Keep its lead | Take shared savings | Beat default zstd on size and both times. Keep expensive probes out. |
| Balanced `-2` | 3–5% | 25–40% | Beat 7-Zip `-mx9` on size and match or beat default zstd on both times. |
| Maximum `-3` | 8–12% | 30–50% | Extend the size lead over 7-Zip and keep packing many times as fast. |

**The long shot for Maximum.** On fresh whole files, aim for a median size gap to paq8px of at most 15%, then 10%, at 200 MB/s or more in each direction
on 16 cores. Report each file, the worst loss and the median. Compare one large file and many small files separately. Record the paq8px version and level.

Why the median? [CompressionAlgo's 100 comparable samples](https://github.com/Dizzident/CompressionAlgo/blob/main/prototype/results/WIDE.md#against-paq8px)
were just 0.6% larger in total than paq8px `-9L`, but the median was 12.5% larger. On [13 whole files](https://github.com/Dizzident/CompressionAlgo/blob/main/prototype/FINDINGS.md#whole-files-not-slices)
against `-8`, the star catalogue was 44.5% smaller and the Samba sources 60.5% larger. Those are the other project's results. Borrow ideas and write our own code and tables.

## First trials

### 1. Give the match finder one less buffer

- [ ] **Pack with less memory.** In [`FarIndex::matches`](../crates/furl-engine/src/codec/lz/far.rs), count candidates before and after removing repeated distances.
  Trace the peak while the temporary list and the parser's list are both alive.
- [ ] For a single search, order and compact directly in the parser's buffer. Leave the two-search merge alone at first.
  Check how much of the saving survives if the parser holds on to a larger buffer for the next block.
- **Try on** a build folder with distant repeats and a stream of scattered values. Count calls that actually take the single-search path.
  Keep it if peak packing RAM falls, the archives are byte-identical and neither direction slows down.

### 2. Let go of earlier bytes as soon as the last copy is made

- [ ] **Unpack with less memory.** In the [large folder benchmark](BENCHMARKS.md#a-large-folder-whose-files-have-much-in-common), `-2` used 3,147 MB to unpack.
  [`Lending`](../crates/furl-engine/src/archive/read.rs) keeps the ranges borrowed from a group until the last reader of any of them finishes.
  First replay just the requests from the index. Compare peak retained bytes today with the peak if each range expired separately.
- [ ] If the gap is large, store neighbouring ranges with the same last reader together. Free each batch at that reader.
  Count the extra bookkeeping and every block restored a second time.
- **Try on** a large build folder, a single file extracted from it, and versions with overlapping copies under a small memory limit.
  Stop if the extra lists cost the saving or restoring data again makes extraction slower.

### 3. Find the unit hidden in a column of floats

A standalone experiment found four fields in 28-byte records in Silesia's `sao`. It restored all 7,251,944 bytes exactly and declined the other eleven files.
The payload took 3,199,001 bytes including its layout. The recorded Furl archives were 4,732,527 bytes at `-2` and 4,454,977 at `-3`.
The experiment was developed on `sao`. Archive overhead, speed and peak RAM are still open.

- [ ] **Try in the lab at `-3`.** Look for a repeating record width in separated windows. Estimate each field's step from gaps between sorted values.
  Store integer counts or their differences, then the exact correction to the predicted bit pattern. Try 128 rows at a time.
- [ ] Charge for the layout, exceptions and literals. Preserve signed zero, subnormals, infinities and every NaN payload bit.
  Fall back to the original bytes whenever the inverse is uncertain or the saving disappears.
- **Try on** fresh sensor readings and coordinates from unrelated sources. Mix in odd headers, partial rows, random floats and compressed data.
  Go further only if whole archives shrink outside `sao`. Measure how much time the detector takes on unrelated data before considering `-2`.

## Finish what is on `experimental`

The [roadmap](ROADMAP.md) records the earlier measurements and outstanding checks. Measure each change alone and then together.
The branch already has a byte guess, SIMD coding of the two half bytes on a miss, and lookups a byte ahead.

| Trial | Evidence so far | Next question |
|---|---|---|
| Text mixing at `-3` | Python and Go archives shrank by about 11–13%. | Does the 5% selection margin pay on whole files? Time extraction with 4, 8, 16 and 32 threads. Check prose and repeated markup that favour sorting or LZ. |
| Undo PNG line filters at `-3` | A separate set of pictures shrank by 6.2%. | Do related pictures still benefit when grouped together? Count the time for undoing and applying the filters. Check `-1` and `-2` for identical output. |
| Warm starts and record positions in LZ | Some sets grew slightly at `-2`. | Separate the two changes. Measure `packages` and `media.tar` in both directions and check the worst size losses. |

Before writing new streams, separate format 5 from released format 4 and select the decoder by group vintage. Keep all released decoders and frozen examples intact.
Fuzz the mixer and revisit the damaged archive in `fuzz --seed 3 --only versions --case 570` before promoting the branch.

## Two bigger bets

**Can LZ and the mixer share a block?** On `sil-samba` and `py.tar`, first count how many bits the mixer spends on stretches that LZ could copy
from an earlier block. Subtract the cost of positions, lengths and boundaries. If enough remains, try coding the gaps with the mixer.
The hard part is keeping blocks independent. Try a model that never needs the copied bytes until the final copy pass. Drop it if that loss of context
costs the saving or if extraction has to wait for earlier blocks.

**Can Balanced choose almost as well as an exhaustive search?** In the lab only, pack the same pieces each eligible way. Compare today's choices with
the best combination after charging for headers, changes of method and lost matches across pieces. If the gap is worth chasing, use only evidence the
survey already gathers to predict which pieces deserve a longer trial. Check `py.tar`, `packages` and `silesia.tar` separately. If even perfect
choices would save little, work on the codecs instead.

## More ideas worth a small experiment

| Idea | First comparison | Reason to stop |
|---|---|---|
| Reuse memory between stages | Trace when the last raw piece, joined stream and far index in [`lz_stream`](../crates/furl-engine/src/archive/thorough.rs) overlap. Reuse storage after its last reader. | Less scratch space on paper leaves the process peak unchanged, or an extra copy costs time. |
| Skip duplicate DEFLATE work | Before [choosing streams](../crates/furl-engine/src/archive/opened.rs), use size and CRC as hints, then compare packed bytes. Count identical members that actually consume the `-2` budget. | Existing deduplication already gets the saving, or checking costs more than replay. Never copy from a hole. |
| A second look at a bad choice | Compare predicted and actual block sizes. On a large miss, sample the runner-up in different places before trying the whole block again. | Ordinary files pay for retries or a trial breaks the time budget. |
| Repeated fields in tables | Try columns, differences and a previous row with the same key against current LZ and sorting. Start with `sil-osdb` and generated CSV with reordered rows. | Row boundaries or keys cost more than they save on new tables. |
| Cheaper predictions on text | Count cycles on correct guesses and misses separately. Try replacing one costly context with the last two outcomes after a byte, at fixed table space. | A stronger guess costs more on misses or loses on long source files. |
| Repeats across a source TAR | On `py.tar`, collect sparse fingerprints during the existing survey. Compare time to first block and bytes saved with the direct path. | A serial pass returns. [An earlier pass](RESEARCH.md) saved 1.4% in size and cost 9% in time. |
| Faster verification | Time the full check, then the slowest tests. Try starting pool workers as work arrives. Keep all cases, thread counts, seeds and assertions. | A fault goes undetected, a test loses coverage, or the whole check takes as long. |

## How to judge a trial

1. Record both commits, build profile, inputs, disk, processor and thread count. Change one thing. Use the [tuning sets](../bench/sets.json) to choose.
   Reserve the check sets until the choice is fixed. If a set already influenced the design, find a fresh one.
2. Use the [measurement tools](DEVELOPMENT.md#measuring). Replay recorded blocks for codec changes. Re-record after a change to selection or transforms.
   Alternate old and new builds under `tools/benchlock.py`. Time both directions with `quick` or release builds. Repeat close calls and report the spread.
3. Compare whole archive bytes, median pack and unpack times and both memory peaks for **each** set. A difference within the noise is unresolved.
   For memory-only changes, compare the archive bytes themselves. A win on one set cannot hide a regression on another.
4. Extract to disk and compare every byte. Check old archives, more than one group, updates, versions, cancellation, refused memory and damaged input.
   Require identical archives across thread counts. Follow the [test guide](DEVELOPMENT.md#testing) and fuzz changes to readers.
5. Record the decision in [RESEARCH.md](RESEARCH.md), including ideas left out. Use one row per set, with each pair in old / new order.

| Trial and commits | Set and level | Threads | Archive B | Pack s | Unpack s | Peak pack MB | Peak unpack MB | Byte check | Decision and reason |
|---|---|---:|---:|---:|---:|---:|---:|---|---|
| | | | | | | | | | |
