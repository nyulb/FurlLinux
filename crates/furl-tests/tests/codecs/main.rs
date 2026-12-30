//! The codecs, each on its own: everything has to come back, whatever its size and kind, and nobody may touch memory
//! outside of his buffers. The fuzzer looks after damaged input.
mod block_sort;
mod columns;
mod foretell;
mod gif;
mod letters;
mod lz;
mod mix;
mod photos;
mod programs;
mod quick;
mod replay;
mod small;
