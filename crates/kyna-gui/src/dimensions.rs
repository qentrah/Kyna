pub(super) fn dimensions(width: i64, height: i64) -> Result<[f32; 2], String> {
    if ![width, height]
        .iter()
        .all(|n| (1..=i32::MAX as i64).contains(n))
    {
        return Err("window dimensions must be positive 32-bit integers".into());
    }
    Ok([width as f32, height as f32])
}
