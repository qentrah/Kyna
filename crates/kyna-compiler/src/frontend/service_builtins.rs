use super::Type;

pub fn namespace(space: &str, member: &str) -> Option<&'static str> {
    Some(match (space, member) {
        ("json", "parse") | ("process", "json") => "jsonParse",
        ("json", "prepare") => "jsonPrepare",
        ("json", "decode") => "jsonDecode",
        ("json", "stringify") | ("process", "stringify") => "jsonStringify",
        ("fs", "readJson") => "readJsonFile",
        ("fs", "writeJson") => "writeJsonFile",
        ("toml", "parse") => "tomlParse",
        ("toml", "stringify") => "tomlStringify",
        ("xml", "parse") => "xmlParse",
        ("xml", "stringify") => "xmlStringify",
        ("http", "server") => "httpServer",
        ("http", "response") => "httpResponse",
        ("http", "json") => "httpJson",
        ("http", "redirect") => "httpRedirect",
        ("http", "fetch") => "fetch",
        ("http", "tryFetch") => "fetchResult",
        ("db", "transaction") => "dbTransaction",
        ("db", "query") | ("db", "execute") => "dbQuery",
        _ => return None,
    })
}

pub fn signature(name: &str, count: usize) -> Option<(&'static str, &'static [Type], Type)> {
    use Type::*;
    Some(match name {
        "jsonParse" => ("service_json_parse", &[Text], Any),
        "jsonPrepare" => ("service_json_prepare", &[Object], Object),
        "jsonDecode" => ("service_json_decode", &[Text, Object], Object),
        "jsonStringify" => ("service_json_stringify", &[Any], Text),
        "readJsonFile" => ("service_read_json", &[Text], Any),
        "writeJsonFile" => ("service_write_json", &[Text, Any], Bool),
        "tomlParse" => ("service_toml_parse", &[Text], Object),
        "tomlStringify" => ("service_toml_stringify", &[Object], Text),
        "xmlParse" => ("service_xml_parse", &[Text], Object),
        "xmlStringify" => ("service_xml_stringify", &[Object], Text),
        "fetch" if count == 1 => ("service_fetch_url", &[Text], Object),
        "fetch" => ("service_fetch", &[Text, Object], Object),
        "fetchResult" if count == 1 => ("service_try_url", &[Text], Object),
        "fetchResult" => ("service_try_fetch", &[Text, Object], Object),
        "http.request" if count == 1 => ("service_request_url", &[Text], Object),
        "http.request" => ("service_request", &[Text, Object], Object),
        "responseText" => ("service_response_text", &[Object], Text),
        "responseJson" => ("service_response_json", &[Object], Any),
        "httpGet" => ("service_http_get", &[Text], Text),
        "httpServer" if count == 0 => ("service_server", &[], Object),
        "httpServer" => ("service_server_options", &[Object], Object),
        "httpResponse" if count == 1 => ("service_reply", &[Any], Object),
        "httpResponse" => ("service_reply_options", &[Any, Object], Object),
        "httpJson" if count == 1 => ("service_reply_json", &[Any], Object),
        "httpJson" => ("service_reply_json_status", &[Any, Int], Object),
        "httpRedirect" if count == 1 => ("service_redirect", &[Text], Object),
        "httpRedirect" => ("service_redirect_status", &[Text, Int], Object),
        "parseIP" => ("service_parse_ip", &[Text], Any),
        "dbTransaction" => ("service_db_transaction", &[Text, Array], Object),
        "dbQuery" if count == 2 => ("service_db", &[Text, Text], Object),
        "dbQuery" => ("service_db_params", &[Text, Text, Array], Object),
        _ => return None,
    })
}
