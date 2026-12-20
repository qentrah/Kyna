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
    check_both(program, expected);
}

#[test]
fn native_and_repl_agree_on_queues_and_distinct_labels() {
    let program = r#"const q = [0, 1, 2, 3];
const alias = q;
print(dequeue(q), dequeue(q));
enqueue(alias, 4);
enqueue(q, 5);
alias[1] = 30;
print(q, q.slice(1, -1), q.concat([6]), peekQueue(alias));
print(pop(q), dequeue(alias), alias);
print(q.reverse(), sort(q));
const words = createQueue();
loop (var i = 0; i < 64; i = i + 1) { enqueue(words, "南" + toString(i % 10)); }
print(unique(words));
print(words.clear(), queueIsEmpty(words), dequeue(words));
"#;
    check_both(
        program,
        "0 1
[2, 30, 4, 5] [30, 4] [2, 30, 4, 5, 6] 2
5 2 [30, 4]
[4, 30] [4, 30]
[南0, 南1, 南2, 南3, 南4, 南5, 南6, 南7, 南8, 南9]
[] true null",
    );
}

fn check_both(program: &str, expected: &str) {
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

#[test]
fn unicode_scalars_are_checked_before_conversion() {
    check_both(
        r#"use std::text as unicode;
print(text.fromCodePoint(65), unicode.fromCodePoint(233), textFromCodePoint(128578));
print(len(text.fromCodePoint(0)),len(text.fromCodePoint(55295)),len(text.fromCodePoint(57344)),len(text.fromCodePoint(1114111)));
print(len("e" + text.fromCodePoint(769)));
try { text.fromCodePoint(-1); } catch (e) { print(e.code); }
try { text.fromCodePoint(55296); } catch (e) { print(e.code); }
try { text.fromCodePoint(57343); } catch (e) { print(e.code); }
try { text.fromCodePoint(1114112); } catch (e) { print(e.code); }
try { text.fromCodePoint(4294967361); } catch (e) { print(e.code); }
"#,
        "A é 🙂
1 1 1 1
2
KTEXT2005
KTEXT2005
KTEXT2005
KTEXT2005
KTEXT2005",
    );
    let source = "print(text.fromCodePoint(false));";
    let d = kyna_sdk::check_detailed(source).unwrap_err();
    assert_eq!(&source[d.start..d.end], "false");
}

#[test]
fn unicode_scalar_indices_match_text_slices() {
    check_both(
        r#"use std::text as unicode;
print(text.codePointAt("A🙂",1),unicode.codePointAt("🙂A",-1),textCodePointAt("é🙂ة",-3));
print(text.codePointAt("e"+text.fromCodePoint(769),1),text.codePointAt(text.fromCodePoint(0),0));
try { text.codePointAt("",0); } catch (e) { print(e.code,e.message); }
try { text.codePointAt("🙂",1); } catch (e) { print(e.code,e.message); }
try { text.codePointAt("🙂",-2); } catch (e) { print(e.code,e.message); }
"#,
        "128578 65 233
769 0
KTEXT2006 text index 0 is outside length 0
KTEXT2006 text index 1 is outside length 1
KTEXT2006 text index -2 is outside length 1",
    );
    for source in [
        r#"print(text.codePointAt(false,0));"#,
        r#"print(text.codePointAt("abc",false));"#,
    ] {
        let d = kyna_sdk::check_detailed(source).unwrap_err();
        assert_eq!(&source[d.start..d.end], "false");
    }
}

#[test]
fn text_find_returns_a_nullable_scalar_index() {
    check_both(
        r#"fn lookup(s:str):int? { return textFind("🙂Az",s); }
print(lookup("A"),lookup("B"),lookup(""),lookup("🙂"));
const missing = textFind("Az","B");
print(missing == null, textFind("Az","z") == 1);
"#,
        "1 null 0 0
true true",
    );
    for source in [
        r#"fn missing():int {return textFind("Az","B");}"#,
        r#"fn found():int {return textFind("Az","A");}"#,
        r#"const index:int = textFind("Az","B");"#,
        r#"fn wrong():bool {return textFind("Az","B");}"#,
    ] {
        assert!(kyna_sdk::check_detailed(source)
            .unwrap_err()
            .message
            .contains("found int?"));
    }
}

#[test]
fn immediate_text_lengths_preserve_scalars_and_evaluate_once() {
    check_both(
        r#"var calls = 0;
fn take():str { calls = calls + 1; return "  İß🙂  "; }
print(len(textLower(take())), len(textUpper(take())), len(textTrim(take())), calls);
print(len(textTrim("")), len(textTrim("   ")), len(textTrim("　é　")));
try { print(len(textLower(textSlice("a", 3)))); } catch(e) { print(e.code); }
"#,
        "7 7 3 3
0 0 1
KTEXT2002",
    );
}

#[test]
fn array_handles_observe_resize_and_preserve_argument_order() {
    check_both(
        r#"var current:array<int> = [1];
const original = current;
fn replaceQueue():int { current = [9]; return 2; }
fn sizes(a:array<int>, b:array<int>):void { print(len(a)); push(b, 3); print(len(a)); }
push(current, replaceQueue());
print(original, current);
sizes(original, original);
print(unique([0,1,2,3,0,1,2,3,0,1,2,3,0,1,2,3,4]));
"#,
        "[1, 2] [9]\n2\n3\n[0, 1, 2, 3, 4]",
    );
}

#[test]
fn slice_lengths_preserve_argument_order_and_range_diagnostics() {
    check_both(
        r#"var calls = 0;
fn bound():int { calls = calls + 1; return calls - 4; }
const s = "é🌏字a";
print(len(textSlice(s,bound(),bound())), calls);
print(len(textSlice(s,-3)), len(textSlice(s,1,-1)), len(textSlice(s,-2,4)));
try { print(len(textSlice(s,-5,-1))); } catch(e) { print(e.code,e.message); }
try { print(len(textSlice(s,5))); } catch(e) { print(e.code,e.message); }
"#,
        "1 2
3 2 2
KTEXT2002 text slice [-5, -1) is outside length 4
KTEXT2002 text slice [5, 4) is outside length 4",
    );
}
