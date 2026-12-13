use serde_json::{json, Value};
use std::{path::Path, time::Instant};

pub struct Metrics<'a> {
    output: Option<&'a Path>,
    start: Instant,
    phases: Vec<Value>,
    native: Vec<Value>,
}
impl<'a> Metrics<'a> {
    pub fn new(output: Option<&'a Path>) -> Self {
        Self {
            output,
            start: Instant::now(),
            phases: vec![],
            native: vec![],
        }
    }
    pub fn record(&mut self, phase: &str) {
        if self.output.is_some() {
            self.phases.push(
                json!({"phase": phase, "nanoseconds": self.start.elapsed().as_nanos() as u64}),
            );
            self.start = Instant::now();
        }
    }
    pub fn native_stages(&mut self) -> impl FnMut(&str) + '_ {
        let mut start = self.output.map(|_| Instant::now());
        let native = &mut self.native;
        move |stage| {
            if let Some(t) = &mut start {
                native.push(json!({"phase": stage, "nanoseconds": t.elapsed().as_nanos() as u64}));
                *t = Instant::now();
            }
        }
    }
    pub fn save(&self, executed: bool) -> Result<(), String> {
        if let Some(path) = self.output {
            let mut report =
                json!({"schema":"kyna.metrics/v1","executed":executed,"phases":self.phases});
            if !self.native.is_empty() {
                report["native_stages"] = json!(self.native);
            }
            crate::project::replace(path, report.to_string().as_bytes())
                .map_err(|e| format!("{}: {e}", path.display()))?;
        }
        Ok(())
    }
}
