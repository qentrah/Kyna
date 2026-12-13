use super::conversion::*;
use super::{array, fail, Array, FromValue, Object, Text};

pub fn service_db_transaction(s: Text, steps: Array) -> Object {
    let values = service_data(&steps.into()).unwrap_or_else(|(_, m)| fail("KDB1002", &m));
    Object::from_value(service_value(service_result(kyna_services::transaction(
        &s, &values,
    ))))
}
pub fn service_db(s: Text, sql: Text) -> Object {
    service_db_params(s, sql, array(vec![]))
}
pub fn service_db_params(s: Text, sql: Text, params: Array) -> Object {
    let values = service_data(&params.into()).unwrap_or_else(|(_, m)| fail("KDB1002", &m));
    Object::from_value(service_value(service_result(kyna_services::query(
        &s, &sql, &values,
    ))))
}
