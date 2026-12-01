use serde_json::{json, Value};
use std::{path::Path, time::Instant};

pub struct Metrics<'a> {
    output: Option<&'a Path>,
    start: Instant,
    phases: Vec<Value>,
}
impl<'a> Metrics<'a> {
    pub fn new(output: Option<&'a Path>) -> Self {
        Self {
            output,
            start: Instant::now(),
            phases: vec![],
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
    pub fn save(&self, executed: bool) -> Result<(), String> {
        if let Some(path) = self.output {
            let report =
                json!({"schema":"kyna.metrics/v1","executed":executed,"phases":self.phases});
            crate::project::replace(path, report.to_string().as_bytes())
                .map_err(|e| format!("{}: {e}", path.display()))?;
        }
        Ok(())
    }
}
