// Additional host and in-memory store functions used by compiled applications.
pub fn log_color(color: Text, message: Text) -> Null {
    let escape = match &*color {
        "black" => 30,
        "red" => 31,
        "green" => 32,
        "yellow" => 33,
        "blue" => 34,
        "magenta" => 35,
        "cyan" => 36,
        "white" => 37,
        "reset" => 0,
        _ => fail("KSTD2004", "unknown log color"),
    };
    if terminal_color() {
        println!("\x1b[{escape}m{message}\x1b[0m");
    } else {
        println!("{message}");
    }
    Null
}

pub fn process_run(command: Text) -> i64 {
    #[cfg(windows)]
    let status = std::process::Command::new("cmd.exe")
        .args(["/D", "/S", "/C", &*command])
        .status();
    #[cfg(not(windows))]
    let status = std::process::Command::new("sh")
        .arg("-c")
        .arg(&*command)
        .status();
    match status {
        #[cfg(unix)]
        Ok(status) => {
            use std::os::unix::process::ExitStatusExt;
            i64::from(status.into_raw())
        }
        #[cfg(not(unix))]
        Ok(status) => i64::from(status.code().unwrap_or(-1)),
        Err(_) => -1,
    }
}

pub fn copy_file(source: Text, destination: Text) -> i64 {
    let mut reader = fs::File::open(&*source).unwrap_or_else(|e| {
        fail_with(
            "KFS2010",
            &format!("open source '{source}': {e}"),
            source.clone().into(),
        )
    });
    // Opening without truncation lets us compare the actual handles before writing,
    // including when the destination is a symlink or hard link to the source.
    let mut writer = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&*destination)
        .unwrap_or_else(|e| {
            fail_with(
                "KFS2010",
                &format!("open destination '{destination}': {e}"),
                destination.clone().into(),
            )
        });
    let error = |e: io::Error| -> ! { fail_with("KFS2010", &e.to_string(), destination.clone().into()) };
    #[cfg(unix)]
    let same = {
        use std::os::unix::fs::MetadataExt;
        let a = reader.metadata().unwrap_or_else(|e| error(e));
        let b = writer.metadata().unwrap_or_else(|e| error(e));
        a.dev() == b.dev() && a.ino() == b.ino()
    };
    #[cfg(windows)]
    let same = same_windows_file(&reader, &writer).unwrap_or_else(|e| error(e));
    #[cfg(not(any(unix, windows)))]
    let same = fs::canonicalize(&*source).ok() == fs::canonicalize(&*destination).ok();
    if same {
        fail(
            "KFS2010",
            "copyFile source and destination must be different paths",
        );
    }
    writer.set_len(0).unwrap_or_else(|e| error(e));
    io::copy(&mut reader, &mut writer).unwrap_or_else(|e| error(e)) as i64
}

#[cfg(windows)]
fn same_windows_file(a: &fs::File, b: &fs::File) -> io::Result<bool> {
    use std::os::windows::io::AsRawHandle;
    // BY_HANDLE_FILE_INFORMATION comprises thirteen consecutive DWORD fields.
    #[link(name = "kernel32")]
    extern "system" {
        fn GetFileInformationByHandle(handle: *mut std::ffi::c_void, info: *mut u32) -> i32;
    }
    fn identity(file: &fs::File) -> io::Result<(u32, u32, u32)> {
        let mut info = [0u32; 13];
        // SAFETY: handle belongs to an open file and the output is correctly sized and aligned.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) } == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok((info[7], info[11], info[12]))
        }
    }
    Ok(identity(a)? == identity(b)?)
}

fn store_matches(record: &Value, id: &Value) -> bool {
    matches!(record,Value::Object(obj) if obj.0.borrow().get("id")==Some(id))
}

pub fn create_api_store(records: Array) -> Object {
    let mut fields = vec![("records".into(), records.clone().into())];
    for (operation, expected) in [
        ("list", 0),
        ("get", 1),
        ("create", 1),
        ("update", 2),
        ("remove", 1),
    ] {
        let records = capture(records.clone());
        let method = closure(expected, vec![records.id()], move |_, _, _, args| {
            arity(expected, args.len());
            let list = records.get();
            match operation {
                "list" => list.into(),
                "get" => list
                    .0
                    .borrow()
                    .iter()
                    .find(|record| store_matches(record, &args[0]))
                    .cloned()
                    .unwrap_or(Null.into()),
                "create" => {
                    if !matches!(args[0], Value::Object(_)) {
                        fail("K0000", "store.create expects an object record");
                    }
                    list.0.borrow_mut().push_back(args[0].clone());
                    args[0].clone()
                }
                "update" => {
                    let Value::Object(update) = &args[1] else {
                        fail("K0000", "store.update expects an id and patch object");
                    };
                    let found = list
                        .0
                        .borrow()
                        .iter()
                        .find(|record| store_matches(record, &args[0]))
                        .cloned();
                    if let Some(Value::Object(target)) = found {
                        let patch = update.0.borrow().clone();
                        target.0.borrow_mut().extend(patch);
                        target.into()
                    } else {
                        Null.into()
                    }
                }
                "remove" => {
                    let mut records = list.0.borrow_mut();
                    let before = records.len();
                    records.retain(|record| !store_matches(record, &args[0]));
                    (records.len() != before).into()
                }
                _ => unreachable!(),
            }
        });
        fields.push((operation.into(), method));
    }
    object(fields)
}
