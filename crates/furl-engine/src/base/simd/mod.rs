//! The instructions that the kernels are made of. They were written for x86-64 with AVX2 and call its instructions by the names that these have there. For
//! other processors the same names stand here and do the same to the last bit, so that every kernel exists once, and all make the same archives.
//!
//! `lanes` says of those with 16 bytes what they do, number by number, for any processor. `neon` has them in the instructions of ARM64. Those with 32 bytes are
//! nearly all two of 16 bytes side by side: `wide`. With the feature `portable` x86-64 takes them from here as well, so that all tests can be run with them;
//! `tests` compares each one with that of the processor, and `neon` with `lanes`.
//!
//! Only what the kernels use is there. Whoever needs another one adds it to `lanes`, to `neon` if that is quicker, to `wide`, and to `tests`.
#[cfg(all(target_arch = "x86_64", not(feature = "portable")))]
pub use core::arch::x86_64::*;

#[cfg(any(not(target_arch = "x86_64"), feature = "portable"))]
pub use own::*;

#[cfg(any(not(target_arch = "x86_64"), feature = "portable", test))]
#[allow(non_camel_case_types, dead_code, clippy::too_many_arguments)]
mod own {
    mod lanes;
    #[cfg(target_arch = "aarch64")]
    mod neon;
    #[cfg(test)]
    mod tests;
    mod wide;

    #[cfg(not(target_arch = "aarch64"))]
    pub use lanes::*;
    #[cfg(target_arch = "aarch64")]
    pub use neon::*;
    pub use wide::*;

    #[cfg(target_arch = "aarch64")]
    type Bytes = core::arch::aarch64::uint8x16_t;
    #[cfg(target_arch = "aarch64")]
    type Floats = core::arch::aarch64::float32x4_t;
    #[cfg(target_arch = "aarch64")]
    type Doubles = core::arch::aarch64::float64x2_t;
    #[cfg(not(target_arch = "aarch64"))]
    type Bytes = [u8; 16];
    #[cfg(not(target_arch = "aarch64"))]
    type Floats = [f32; 4];
    #[cfg(not(target_arch = "aarch64"))]
    type Doubles = [f64; 2];

    #[derive(Clone, Copy, Debug)]
    #[repr(C, align(16))]
    pub struct __m128i(Bytes);
    #[derive(Clone, Copy, Debug)]
    #[repr(C, align(16))]
    pub struct __m128(Floats);
    #[derive(Clone, Copy, Debug)]
    #[repr(C, align(16))]
    pub struct __m128d(Doubles);
    #[derive(Clone, Copy, Debug)]
    #[repr(C, align(32))]
    pub struct __m256i([__m128i; 2]);
    #[derive(Clone, Copy, Debug)]
    #[repr(C, align(32))]
    pub struct __m256([__m128; 2]);
    #[derive(Clone, Copy, Debug)]
    #[repr(C, align(32))]
    pub struct __m256d([__m128d; 2]);

    pub const _MM_HINT_T0: i32 = 3;
    pub const _MM_HINT_T1: i32 = 2;
    pub const _MM_HINT_ET0: i32 = 7;
    pub const _CMP_GT_OQ: i32 = 30;

    /// The same bytes, seen as something else that has as many.
    #[inline(always)]
    unsafe fn seen<T: Copy, U: Copy>(x: T) -> U {
        const { assert!(size_of::<T>() == size_of::<U>()) };
        core::mem::transmute_copy(&x)
    }
}
