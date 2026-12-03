use super::Type;
pub(super) fn signature(name: &str) -> Option<(&'static str, &'static [Type], Type)> {
    use Type::*;
    Some(match name {
        "geometryOrientation" => ("geometry_orientation", &[Array, Array, Array], Int),
        "geometryDistance" => ("geometry_distance", &[Array, Array], Float),
        "geometryIntersection" => (
            "geometry_intersection",
            &[Array, Array, Array, Array],
            Array,
        ),
        "geometryHull" => ("geometry_hull", &[Array], Array),
        "geometryLoadMesh" => ("geometry_load_mesh", &[Text], Int),
        "geometryInspectMesh" => ("geometry_inspect_mesh", &[Int], Array),
        "geometryVolume" => ("geometry_volume", &[Int], Float),
        "mlTrain" => ("ml_train", &[Array, Array], Int),
        "mlPredict" => ("ml_predict", &[Int, Array], Array),
        "mlDispose" => ("ml_dispose", &[Int], Void),
        _ => return None,
    })
}
