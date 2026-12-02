use nalgebra::{DMatrix, DVector};

pub struct Regression {
    coefficients: DVector<f64>,
}

fn observations(features: &[Vec<f64>]) -> Result<DMatrix<f64>, String> {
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
    Ok(DMatrix::from_fn(count, features.len() + 1, |i, j| {
        if j == 0 {
            1.0
        } else {
            features[j - 1][i]
        }
    }))
}
impl Regression {
    pub fn train(features: &[Vec<f64>], responses: &[f64]) -> Result<Self, String> {
        let x = observations(features)?;
        if responses.len() != x.nrows() || responses.iter().any(|n| !n.is_finite()) {
            return Err("one finite response per observation is required".into());
        }
        let scale = f64::EPSILON * x.nrows().max(x.ncols()) as f64;
        let svd = x.svd(true, true);
        let threshold = svd.singular_values.max() * scale;
        let coefficients = svd
            .solve(&DVector::from_column_slice(responses), threshold)
            .map_err(str::to_owned)?;
        if coefficients.iter().any(|n| !n.is_finite()) {
            return Err("regression produced non-finite parameters".into());
        }
        Ok(Self { coefficients })
    }
    pub fn predict(&self, features: &[Vec<f64>]) -> Result<Vec<f64>, String> {
        let x = observations(features)?;
        if x.ncols() != self.coefficients.len() {
            return Err("prediction feature count differs from training".into());
        }
        let out = x * &self.coefficients;
        if out.iter().any(|n| !n.is_finite()) {
            return Err("prediction produced non-finite output".into());
        }
        Ok(out.as_slice().to_vec())
    }
}
