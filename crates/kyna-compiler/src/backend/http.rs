//! Recognize handlers whose entire result is an unmodified text response.
//! Keep the ordinary function for direct calls and dispatch after middleware.
use super::{without_site, Expr, Function, Stmt, Type};

fn unboxed(expr: &Expr) -> &Expr {
    match without_site(expr) {
        Expr::BoxValue(inner) => without_site(inner),
        expr => expr,
    }
}

pub(super) fn direct_body(function: &Function) -> Option<String> {
    if !matches!(function.params.as_slice(), [Type::Any | Type::Object])
        || !matches!(function.result, Type::Object | Type::Any)
    {
        return None;
    }
    let [Stmt::Site(_), Stmt::Return(value)] = function.body.as_slice() else {
        return None;
    };
    let Expr::Builtin(builtin, args) = unboxed(value) else {
        return None;
    };
    let ("service_reply", [body]) = (builtin.runtime, args.as_slice()) else {
        return None;
    };
    match unboxed(body) {
        Expr::Text(text) => Some(format!("ServiceBody::Static({text:?})")),
        Expr::Member(receiver, key)
            if matches!(unboxed(receiver), Expr::Local(0))
                && matches!(key.as_str(), "method" | "path" | "body") =>
        {
            Some(format!(
                "ServiceBody::Owned(std::mem::take(&mut _request.{key}))"
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_single_return_handlers_can_skip_object_creation() {
        let body = |source: &str| {
            let program = crate::frontend::parse(source).unwrap();
            direct_body(&program.functions[0])
        };
        assert!(body(r#"fn f(r:any):any {return httpResponse("hi");}"#).is_some());
        for field in ["body", "method", "path"] {
            assert!(body(&format!(
                "fn f(r:any):any {{return httpResponse(r.{field});}}"
            ))
            .is_some());
        }
        for source in [
            r#"fn f(r:any):any { print(r); return httpResponse("hi"); }"#,
            "fn f(r:any):any { return httpResponse(r.headers); }",
            "fn f(r:any):any { return httpResponse(r.body, {status: 202}); }",
            "fn f(r:any):any { return httpJson(r.body); }",
            r#"fn f(r:int):any { return httpResponse("hi"); }"#,
        ] {
            assert!(body(source).is_none(), "{source}");
        }
    }
}
