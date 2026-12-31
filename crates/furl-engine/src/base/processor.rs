//! On x86-64 everything here is compiled for processors with AVX2 and BMI2. On an older one the programs would end at some instruction
//! with nothing but a number for an error, or worse: count zeros wrongly, because LZCNT runs as BSR there. So this looks
//! before any other code of theirs runs, and is written in the instructions that every x86-64 processor has. On ARM64 it is the instructions for CRC-32C that
//! the very first ones did not have.
pub use super::system::look_at_processor;

/// Leaf 1, ecx: FMA, MOVBE, OSXSAVE, AVX, F16C. With OSXSAVE the system saves more than the first registers, and XGETBV tells what.
#[cfg(target_arch = "x86_64")]
pub const FACTS_1: u32 = 1 << 12 | 1 << 22 | 1 << 27 | 1 << 28 | 1 << 29;
/// Leaf 7, ebx: BMI1, AVX2, BMI2.
#[cfg(target_arch = "x86_64")]
pub const FACTS_7: u32 = 1 << 3 | 1 << 5 | 1 << 8;
/// Leaf 0x80000001, ecx: LZCNT.
#[cfg(target_arch = "x86_64")]
pub const FACTS_8: u32 = 1 << 5;
/// What has to be saved whenever another program gets the processor: both halves of the wide registers. The processor knows that as well. The system is not asked for anything: before version 2004
/// Windows 10 says of every processor that it has no AVX2.
#[cfg(target_arch = "x86_64")]
pub const SAVED: u32 = 1 << 1 | 1 << 2;
/// In a console. The end of the line is that of the system.
pub const TOO_OLD: &str = if cfg!(target_arch = "aarch64") {
    "furl: this program needs a processor with instructions for CRC-32 (ARMv8.1, and most with ARMv8.0)\n"
} else if cfg!(windows) {
    "furl: this program needs a processor with AVX2 and BMI2 (Intel's since 2013, AMD's since 2015)\r\n"
} else {
    "furl: this program needs a processor with AVX2 and BMI2 (Intel's since 2013, AMD's since 2015)\n"
};

/// For the programs.
#[macro_export]
macro_rules! checks_processor {
    () => {
        $crate::before_everything!(LOOK_AT_PROCESSOR, $crate::base::processor::look_at_processor);
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn this_one_is_good_enough() {
        assert_eq!(unsafe { super::look_at_processor() }, 0);
    }
}
