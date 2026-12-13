use super::Text;

pub fn service_sha256(source: Text) -> Text {
    kyna_services::sha256(&source).into()
}
