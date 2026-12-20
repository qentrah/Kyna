use super::*;

#[test]
fn specializes_only_arrays_with_supported_local_uses() {
    let program = crate::frontend::parse(
        r#"fn run(): int {
                var isolated: array<int> = [];
                push(isolated, 2);
                isolated[0] = 3;
                var aliased: array<int> = [];
                var alias = aliased;
                var captured: array<int> = [];
                fn get(): int { return captured[0]; }
                var reassigned: array<int> = [];
                reassigned = [4];
                return isolated[0];
            }"#,
    )
    .unwrap();
    let function = &program.functions[0];
    let isolated = function
        .body
        .iter()
        .find_map(|statement| match statement {
            Stmt::LetScalarArray(slot, _, _) => Some(*slot),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        analyze(&function.body, &function.cells)
            .into_keys()
            .collect::<Vec<_>>(),
        [isolated]
    );
}

#[test]
fn distinguishes_fixed_resizable_and_shared_float_arrays() {
    let program = crate::frontend::parse(
        r#"fn run(): float {
                var fixed: array<float> = [1.0, 2.0];
                fixed[0] = 3.0;
                var shrinking: array<float> = [2.5];
                var discarded = shrinking.pop();
                var shared: array<float> = [4.0];
                var alias = shared;
                alias[0] = 5.0;
                if (len(fixed) > 0) { return fixed[0] + shared[0]; }
                return 0.0;
            }"#,
    )
    .unwrap();
    let function = &program.functions[0];
    let arrays = analyze(&function.body, &function.cells);
    assert_eq!(
        arrays
            .values()
            .map(|array| (&array.element, array.can_resize))
            .collect::<Vec<_>>(),
        [(&Type::Float, false), (&Type::Float, true)]
    );
}

#[test]
fn bulk_loops_only_hoist_stable_bounds() {
    let program = crate::frontend::parse(
        r#"fn run(): void {
                var source: array<int> = [1, 2, 3];
                var destination: array<int> = [0, 0, 0];
                loop (var i = 0; i < len(source); i = i + 1) { destination[i] = source[i]; }
                loop (var i = 0; i < 1 + 2; i = i + 1) { destination[i] = 4; }
                var growing: array<int> = [1];
                loop (var i = 0; i < len(growing); i = i + 1) { push(growing, 0); }
                loop (var i = 0; i < len(source); i = i + 1) { push(growing, 0); }
                loop (var i = 0; i < len(source); i = i + 1) { push(growing, i); }
                loop (var i = 0; i < len(growing); i = i + 1) { push(growing, i); }
            }"#,
    )
    .unwrap();
    let code = super::super::emit(&program).code;
    assert_eq!(code.matches("rt::local_scalar_copy(").count(), 1);
    assert_eq!(code.matches("rt::local_int_fill(").count(), 1);
    assert_eq!(code.matches("rt::local_int_append(").count(), 1);
    assert_eq!(code.matches("rt::local_int_append_range(").count(), 1);
}

#[test]
fn heap_statistics_in_nested_functions_preserve_array_allocations() {
    let program = crate::frontend::parse(
        r#"fn run(): void {
                var values: array<int> = [];
                push(values, 1);
                fn stats(): void { print(gcStats()); }
                stats();
            }
            run();"#,
    )
    .unwrap();
    assert!(observes_heap(&program));
    assert!(!super::super::emit(&program)
        .code
        .contains("Vec<i64> = vec!"));
}
