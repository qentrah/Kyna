use std::{
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn native_and_repl_agree_on_text_and_range_errors() {
    let program = r#"const v = "é🙂x";
print(textSlice(v, -2, -1), textSlice(v, 1, -1), textSlice(v, -2, 3));
const header = "X-Trace-Id";
print(textLower(header), textUpper(header), header);
try { textSlice(v, -4); } catch (e) { print(e.code, e.message); }
try { textSlice("🌎🌎🌎🌎🌎", -17); } catch (e) { print(e.code, e.message); }
try { textSlice(v, 2, 1); } catch (e) { print(e.code, e.message); }
try { textSlice(v, -9223372036854775807 - 1, -1); } catch (e) { print(e.code, e.message); }
try { textSlice(v, 0, 9223372036854775807); } catch (e) { print(e.code, e.message); }
"#;
    let expected = "🙂 🙂 🙂x
x-trace-id X-TRACE-ID X-Trace-Id
KTEXT2002 text slice [-4, 3) is outside length 3
KTEXT2002 text slice [-17, 5) is outside length 5
KTEXT2002 text slice [2, 1) is outside length 3
KTEXT2002 text slice [-9223372036854775808, -1) is outside length 3
KTEXT2002 text slice [0, 9223372036854775807) is outside length 3";
    for args in [["run", "-"], ["repl", "--no-interactive"]] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_ky"))
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(program.as_bytes()).unwrap();
        if args[0] == "repl" {
            writeln!(stdin, ":quit").unwrap();
        }
        drop(stdin);
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout)
            .unwrap()
            .replace("\r\n", "\n");
        let result = if args[0] == "repl" {
            stdout.split_once('\n').unwrap().1.replace(">> ", "")
        } else {
            stdout
        };
        assert_eq!(result.trim(), expected, "{args:?}");
    }
}
