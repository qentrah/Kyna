use super::Type;

pub(super) fn signature(name: &str, count: usize) -> Option<(&'static str, &'static [Type], Type)> {
    use Type::*;
    Some(match (name, count) {
        ("logColor", _) => ("log_color", &[Text, Text], Void),
        ("slogInfo", 1) => ("service_info", &[Text], Void),
        ("slogInfo", _) => ("service_info_fields", &[Text, Any], Void),
        ("slogWarn", 1) => ("service_warn", &[Text], Void),
        ("slogWarn", _) => ("service_warn_fields", &[Text, Any], Void),
        ("slogError", 1) => ("service_error", &[Text], Void),
        ("slogError", _) => ("service_error_fields", &[Text, Any], Void),
        ("createApiStore", _) => ("create_api_store", &[Array], Object),
        ("cryptoHmacSha256", _) => ("service_hmac_sha256", &[Text, Text], Text),
        ("cryptoVerifyHmacSha256", _) => ("service_verify_hmac_sha256", &[Text, Text, Text], Bool),
        ("cryptoSha256", _) => ("service_sha256", &[Text], Text),
        ("copyFile", _) => ("copy_file", &[Text, Text], Int),
        ("processRun" | "build", _) => ("process_run", &[Text], Int),
        _ => return None,
    })
}
