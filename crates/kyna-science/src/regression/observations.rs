pub(super) fn count(features: &[Vec<f64>]) -> Result<usize, String> {
    let count = features
        .first()
        .map(Vec::len)
        .filter(|n| *n != 0)
        .ok_or("features must contain observations")?;
    if features.len() > 10_000_000 / count {
        return Err("feature matrix exceeds ten million values".into());
    }
    if features
        .iter()
        .any(|row| row.len() != count || row.iter().any(|n| !n.is_finite()))
    {
        return Err("feature rows must have equal length and finite values".into());
    }
    Ok(count)
}
