use serde_json::{json, Value};
use std::{env, error::Error, fs};

const STORE: &str = "tasks.json";

fn save(tasks: &[Value]) -> Result<(), Box<dyn Error>> {
    fs::write(STORE, serde_json::to_vec(tasks)?)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let count: usize = env::args().nth(1).ok_or("missing task count")?.parse()?;
    let mut tasks = Vec::new();
    for i in 0..count {
        tasks.push(json!({"title": format!("Task {i}"), "done": false}));
        save(&tasks)?;
    }
    for step in [2, 6] {
        for i in (0..count).step_by(step) {
            let done = tasks[i]["done"].as_bool().ok_or("invalid task state")?;
            tasks[i]["done"] = Value::Bool(!done);
            save(&tasks)?;
        }
    }
    let loaded: Value = serde_json::from_slice(&fs::read(STORE)?)?;
    println!("{}", serde_json::to_string(&loaded)?);
    Ok(())
}
