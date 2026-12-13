fn portable(bytes: &[u8]) -> u64 {
    bytes.iter().map(|&b| b as u64).sum()
}
#[cfg(not(all(target_arch = "aarch64", target_feature = "neon")))]
pub(super) fn sum(bytes: &[u8]) -> u64 {
    portable(bytes)
}

#[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
pub(super) fn sum(bytes: &[u8]) -> u64 {
    let mut sum = 0;
    for block in bytes.chunks(8192) {
        let (groups, tail) = block.as_chunks::<64>();
        if !groups.is_empty() {
            let partial: u32;
            // SAFETY: Each iteration loads one complete 64-byte group. NEON
            // supports unaligned loads. At most 128 groups contribute two bytes
            // per u16 lane (128 * 2 * 255 = 65,280). Widen before reducing.
            unsafe {
                std::arch::asm!(
                    "movi v0.8h, #0",
                    "movi v1.8h, #0",
                    "movi v2.8h, #0",
                    "movi v3.8h, #0",
                    "2:",
                    "ld1 {{v4.16b, v5.16b, v6.16b, v7.16b}}, [{src}], #64",
                    "uadalp v0.8h, v4.16b",
                    "uadalp v1.8h, v5.16b",
                    "uadalp v2.8h, v6.16b",
                    "uadalp v3.8h, v7.16b",
                    "subs {left}, {left}, #1",
                    "b.ne 2b",
                    "uaddlp v0.4s, v0.8h",
                    "uadalp v0.4s, v1.8h",
                    "uadalp v0.4s, v2.8h",
                    "uadalp v0.4s, v3.8h",
                    "addv s0, v0.4s",
                    "umov {result:w}, v0.s[0]",
                    src = inout(reg) groups.as_ptr() => _,
                    left = inout(reg) groups.len() => _,
                    result = lateout(reg) partial,
                    out("v0") _, out("v1") _, out("v2") _, out("v3") _,
                    out("v4") _, out("v5") _, out("v6") _, out("v7") _,
                    options(readonly, nostack, pure)
                );
            }
            sum += u64::from(partial);
        }
        sum += portable(tail);
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_rust_for_offsets_tails_and_full_lanes() {
        let mut bytes = vec![255; 2 * 8192 + 128];
        for pattern in 0..2 {
            if pattern == 1 {
                for (i, byte) in bytes.iter_mut().enumerate() {
                    *byte = (i * 37 + i / 11) as u8;
                }
            }
            for offset in 0..16 {
                for length in (0..129).chain([8191, 8192, 8193, 16384, 16447]) {
                    let input = &bytes[offset..offset + length];
                    assert_eq!(sum(input), portable(input));
                }
            }
        }
    }

    #[test]
    #[ignore = "release-mode checksum timing"]
    fn compare_checksum_kernels() {
        let data: Vec<u8> = (0..=255).cycle().take(8192).collect();
        let expected = portable(&data) * 150_000;
        let mut cases = [("rust", portable as fn(&[u8]) -> u64), ("selected", sum)];
        for round in 0..9 {
            for (name, kernel) in cases {
                let start = std::time::Instant::now();
                let mut total = 0;
                for _ in 0..150_000 {
                    total += kernel(std::hint::black_box(&data));
                }
                let elapsed = start.elapsed();
                assert_eq!(total, expected);
                if round > 0 {
                    println!("{name} {}", elapsed.as_nanos());
                }
            }
            cases.reverse();
        }
    }
}
