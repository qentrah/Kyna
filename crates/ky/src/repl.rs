mod editor;
use kyna_sdk::{tokenize, Session};
use std::{
    ffi::OsString,
    io::{self, IsTerminal, Write},
    path::Path,
};

const COMMANDS: &[&str] = &[
    ":ast", ":tokens", ":project", ":history", ":keys", ":cancel", ":clear", ":reset", ":quit",
    ":help",
];

pub fn run(args: &[OsString]) -> Result<(), String> {
    if args.iter().any(|arg| {
        !matches!(
            arg.to_str(),
            Some("--no-color" | "--no-interactive" | "--quiet")
        )
    }) {
        return Err("usage: ky repl".into());
    }
    let interactive = !args.iter().any(|arg| arg == "--no-interactive")
        && io::stdin().is_terminal()
        && io::stdout().is_terminal();
    let mut history = Vec::new();
    let mut pending = String::new();
    let mut session = Session::default();
    println!(
        "Kyna {} · interactive playground",
        env!("CARGO_PKG_VERSION")
    );
    if interactive {
        println!("  ↑↓ history  ←→ edit  click cursor  :help commands");
    }
    let stdin = io::stdin();
    loop {
        let prompt = if pending.is_empty() { ">> " } else { ".. " };
        let line = if interactive {
            match editor::read(prompt, &history).map_err(|e| e.to_string())? {
                Some(line) => line,
                None => break,
            }
        } else {
            print!("{prompt}");
            io::stdout().flush().map_err(|e| e.to_string())?;
            let mut line = String::new();
            if stdin.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
                break;
            }
            line.trim_end_matches(['\r', '\n']).to_owned()
        };
        if !line.is_empty() && history.last() != Some(&line) {
            history.push(line.clone());
        }
        match line.trim() {
            ":q"|":quit" => break,
            ":help"|":commands"=>println!("{}", COMMANDS.join("  ")),
            ":keys"=>println!("Left/Right move the cursor. Up/Down browse history. Left click places the cursor. Home/End jump. Esc cancels input. Ctrl-D exits."),
            ":history"=>for (i,line) in history.iter().enumerate(){println!("  {}  {line}",i+1);},
            ":reset"=>{session=Session::default();pending.clear();println!("session reset");}
            ":cancel"=>{pending.clear();println!("input cancelled");}
            ":clear"=>if interactive {print!("\x1b[2J\x1b[H");}else{println!("terminal clear requested");},
            ":project"=>match crate::project::entry(Path::new(".")) {Ok(entry)=>println!("Project context\nEntry:     {}",entry.display()),Err(_)=>println!("Project context\nStatus:    not initialized\nWorkspace: {}",std::env::current_dir().map_err(|e|e.to_string())?.display())},
            s if s.starts_with(":tokens ")=>for t in tokenize(&s[8..]) {println!("{}:{} {}  {}",t.line,t.column,t.kind,t.text);},
            s if s.starts_with(":ast ")=>match kyna_sdk::modules::ModuleProgram::check(Path::new("<repl>"),&s[5..],&Default::default()) {
                Ok(program)=>for d in program.declarations(){println!("({} {} @{}:{})",d.kind,d.name,d.line,d.column);},
                Err(e)=>eprintln!("{e}"),
            },
            s if s.starts_with(':')=>eprintln!("unknown REPL command '{s}'"),
            _=>{
                pending.push_str(&line);
                pending.push('\n');
                let tokens=tokenize(&pending);
                let mut depth=0i32;
                for t in &tokens {
                    match t.text {"{"|"("|"["=>depth+=1,"}"|")"|"]"=>depth-=1,_=>()}
                }
                if depth>0 || tokens.iter().any(|t|t.error.is_some_and(|(_,m)|m.contains("unterminated"))) {continue;}
                if let Err(e)=session.submit(&pending) {eprintln!("{e}");}
                pending.clear();
            }
        }
    }
    if !pending.is_empty() {
        eprintln!("incomplete input at end of REPL");
    }
    Ok(())
}
