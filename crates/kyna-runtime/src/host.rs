use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub fn os_name() -> Text {
    match std::env::consts::OS {
        "windows" => "windows",
        "macos" | "ios" => "macos",
        "linux" | "android" => "linux",
        "freebsd" => "freebsd",
        _ => "unknown",
    }
    .into()
}
pub fn os_architecture() -> Text {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x64",
        "x86" => "x86",
        "arm" => "arm",
        _ => "unknown",
    }
    .into()
}
pub fn working_directory() -> Text {
    std::env::current_dir()
        .unwrap_or_else(|e| fail("KHOST2001", &format!("read current working directory: {e}")))
        .to_string_lossy()
        .into_owned()
        .into()
}
pub fn terminal_interactive() -> bool {
    io::stdout().is_terminal()
}
pub fn terminal_color() -> bool {
    match std::env::var("KYNA_COLOR").as_deref() { Ok("always") => return true, Ok("never") => return false, _ => () }
    terminal_interactive()
        && std::env::var_os("NO_COLOR").is_none()
        && std::env::var_os("TERM").as_deref() != Some(std::ffi::OsStr::new("dumb"))
}
pub fn process_env(key: Text) -> Value {
    std::env::var(&*key)
        .ok()
        .map(|s| Value::Text(s.into()))
        .unwrap_or(Value::Null(Null))
}
pub fn read_file(path: Text) -> Text {
    let data = fs::read(&*path).unwrap_or_else(|_| {
        fail(
            "KFS2001",
            &format!("read file '{path}': path is missing or permission was denied"),
        )
    });
    decode_file(data)
}
fn decode_file(data:Vec<u8>)->Text {
    String::from_utf8(data)
        .unwrap_or_else(|e| {
            fail(
                "KTEXT2001",
                &format!(
                    "text contains invalid UTF-8 at byte {}",
                    e.utf8_error().valid_up_to()
                ),
            )
        })
        .into()
}
pub fn write_file(path: Text, content: Text) -> bool {
    let mut file = fs::File::create(&*path).unwrap_or_else(|_| {
        fail(
            "KFS2002",
            &format!("write file '{path}': parent is missing or permission was denied"),
        )
    });
    file.write_all(content.as_bytes()).unwrap_or_else(|_| {
        fail(
            "KFS2002",
            &format!("write file '{path}': not all bytes reached storage"),
        )
    });
    true
}
pub fn file_exists(path: Text) -> bool {
    Path::new(&*path)
        .try_exists()
        .unwrap_or_else(|e| fail("KFS2003", &format!("inspect path '{path}': {e}")))
}
pub fn create_directory(path: Text) -> bool {
    fs::create_dir_all(&*path)
        .unwrap_or_else(|e| fail("KFS2004", &format!("create directory '{path}': {e}")));
    Path::new(&*path).is_dir()
}
pub fn remove_path(path: Text) -> bool {
    let remove = || -> io::Result<()> {
        if fs::symlink_metadata(&*path)?.is_dir() {
            fs::remove_dir(&*path)
        } else {
            fs::remove_file(&*path)
        }
    };
    match remove() {
        Ok(()) => true,
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(e) => fail("KFS2005", &format!("remove path '{path}': {e}")),
    }
}
pub fn list_directory(path: Text) -> Array {
    let error = |e| fail("KFS2006", &format!("list directory '{path}': {e}"));
    let entries = fs::read_dir(&*path).unwrap_or_else(error);
    let mut names = Vec::new();
    for entry in entries {
        let name = entry
            .unwrap_or_else(|e| fail("KFS2006", &format!("list directory '{path}': {e}")))
            .file_name();
        names.push(name.to_string_lossy().into_owned());
    }
    names.sort();
    array(names.into_iter().map(|s| Value::Text(s.into())).collect())
}
pub fn time_now() -> i64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_nanos() as i64
}
pub fn clock_ms() -> i64 {
    time_now() / 1_000_000
}
pub fn time_sleep(ms: i64) -> Null {
    if ms > 0 {
        std::thread::sleep(Duration::from_millis(ms as u64));
    }
    Null
}
pub fn sleep(ms: i64) -> Null {
    if ms < 0 {
        fail("KTIME2002", "sleep duration cannot be negative");
    }
    time_sleep(ms)
}
pub fn wait(ms: i64) -> Null {
    if ms < 0 {
        fail("KTIME2002", "wait duration cannot be negative");
    }
    time_sleep(ms)
}
pub fn profile_log(label: Text, elapsed: Value) -> Null {
    println!("[profile] {label}: {elapsed} ms");
    Null
}
