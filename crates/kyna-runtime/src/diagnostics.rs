#[derive(Clone, Copy)]
pub struct Site {
    pub file: &'static str,
    pub line: usize,
    pub column: usize,
    pub start: usize,
    pub end: usize,
}
// Generated sites are static. Each operation saves one pointer, even in nested expressions.
thread_local! {
    static CALLS: RefCell<Vec<(&'static str, Option<&'static Site>)>> = const { RefCell::new(Vec::new()) };
}
pub struct CallFrame;
pub fn frame(name: &'static str) -> CallFrame {
    CALLS.with_borrow_mut(|calls| calls.push((name, None)));
    CallFrame
}
impl Drop for CallFrame {
    fn drop(&mut self) { CALLS.with_borrow_mut(|calls| calls.pop()); }
}
pub fn at(site: &'static Site) {
    CALLS.with_borrow_mut(|calls| {
        if let Some(call) = calls.last_mut() {call.1 = Some(site);}
    });
}

pub struct OperationSite(Option<&'static Site>);

pub fn operation(site: &'static Site) -> OperationSite {
    OperationSite(CALLS.with_borrow_mut(|calls| calls.last_mut().and_then(|call| call.1.replace(site))))
}

impl Drop for OperationSite {
    fn drop(&mut self) {
        CALLS.with_borrow_mut(|calls| {
            if let Some(call) = calls.last_mut() {
                call.1 = self.0;
            }
        });
    }
}

fn quote_diagnostic(s: &str) -> String {
    use std::fmt::Write;
    let mut out=String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            ch if ch < ' ' => {write!(out,"\\u{:04x}",ch as u32).unwrap();}
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}
#[inline]
pub fn json_diagnostics() -> bool {
    std::env::var_os("KYNA_DIAGNOSTIC_FORMAT").as_deref() == Some(std::ffi::OsStr::new("json"))
}
fn report_error(code: &str, message: &str) -> ! {
    if json_diagnostics() {
        let (site, frames)=CALLS.with_borrow(|calls|{
            let site=calls.iter().rev().find_map(|(_,s)|*s);
            let mut frames=Vec::new();
            for (name, location) in calls.iter().rev() {
                if let Some(s)=location {
                    frames.push(format!(r#"{{"function":{},"file":{},"line":{},"column":{}}}"#,quote_diagnostic(name),quote_diagnostic(s.file),s.line,s.column));
                }
            }
            (site,frames.join(","))
        });
        let (file,range) = site.map_or_else(||(String::from("null"), String::from("null")),|s|{
            (quote_diagnostic(s.file),format!(r#"{{"start":{{"line":{},"column":{}}},"end":{{"line":{},"column":{}}},"bytes":{{"start":{},"end":{}}}}}"#,s.line,s.column,s.line,s.column+s.end-s.start,s.start,s.end))
        });
        eprintln!(r#"{{"schema":"kyna.diagnostic/v1","version":1,"diagnostics":[{{"code":{},"category":"runtime","severity":"error","message":{},"file":{file},"range":{range},"labels":[],"notes":[],"help":"","causes":[],"callFrames":[{frames}]}}]}}"#,quote_diagnostic(code),quote_diagnostic(message));
    } else {
        eprintln!("{code}: {message}");
    }
    std::process::exit(1)
}
