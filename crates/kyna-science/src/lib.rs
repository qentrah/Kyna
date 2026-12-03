//! Geometry and regression operations for Kyna native programs.
mod geometry;
mod mesh;
mod regression;
pub use geometry::*;
pub use mesh::Mesh;
pub use regression::Regression;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn regression_includes_intercept_and_checks_input_shapes() {
        let model = Regression::train(&[vec![1., 2., 3.]], &[3., 5., 7.]).unwrap();
        for (a, b) in model
            .predict(&[vec![4., 5.]])
            .unwrap()
            .iter()
            .zip([9., 11.])
        {
            assert!((a - b).abs() < 1e-12);
        }
        assert!(model.predict(&[vec![1.], vec![1.]]).is_err());
        assert!(Regression::train(&[vec![1.]], &[]).is_err());
    }
    #[test]
    fn hull_discards_duplicate_and_interior_points() {
        let a = [0., 0.];
        let b = [1., 0.];
        let c = [1., 1.];
        let d = [0., 1.];
        assert_eq!(hull(vec![d, a, c, b, c, [0.5, 0.5]]), [a, b, c, d]);
        assert_eq!(intersection(a, c, b, d), [[0.5, 0.5]]);
        assert_eq!(orientation(a, b, [1., 1e-14]), 1);
    }
}
