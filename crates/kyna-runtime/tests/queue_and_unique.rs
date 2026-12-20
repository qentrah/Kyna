use kyna_runtime::{
    array, array_clear, array_concat, array_index_write, array_reverse, array_slice,
    collect_garbage, create_queue, dequeue, object, peek_queue, pop, push, queue_is_empty, sorted,
    unique, Float, Null, Value,
};
use std::rc::Rc;

#[test]
fn queue_aliases_match_a_contiguous_reference_through_wrap_and_growth() {
    let q = create_queue();
    let alias = q.clone();
    let mut reference = Vec::new();
    for i in 0..2000 {
        if i % 3 != 0 && !reference.is_empty() {
            assert!(dequeue(alias.clone()) == reference.remove(0));
        }
        push(q.clone(), Value::Int(i));
        reference.push(Value::Int(i));
        if i % 11 == 0 {
            assert!(pop(q.clone()) == reference.pop().unwrap());
        }
        if !reference.is_empty() {
            array_index_write(&alias, 0, Value::Int(-i));
            reference[0] = Value::Int(-i);
            assert!(peek_queue(q.clone()) == reference[0]);
        }
        assert!(q.elements() == reference);
        if reference.len() >= 4 {
            let part = array_slice(alias.clone(), 1, -1);
            assert!(part.elements() == reference[1..reference.len() - 1]);
        }
    }
    let joined = array_concat(vec![q.clone().into(), alias.clone().into()]);
    assert!(joined.elements() == [reference.as_slice(), reference.as_slice()].concat());
    array_reverse(alias.clone());
    reference.reverse();
    assert!(q.elements() == reference);
    reference.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert!(sorted(q.clone()).elements() == reference);
    array_clear(alias);
    assert!(queue_is_empty(q.clone()));
    assert!(dequeue(q.clone()) == Value::Null(Null));
    assert!(pop(q) == Value::Null(Null));
}

#[test]
fn popped_queue_entries_release_references_and_cycles_are_collected() {
    let q = create_queue();
    let marker: Rc<str> = "alive".into();
    let weak = Rc::downgrade(&marker);
    push(q.clone(), Value::Text(marker));
    push(q.clone(), q.clone().into());
    drop(dequeue(q.clone()));
    assert!(weak.upgrade().is_none());
    let label: Rc<str> = "cycle".into();
    let weak = Rc::downgrade(&label);
    push(q.clone(), Value::Text(label));
    collect_garbage();
    assert_eq!(q.to_string(), "[<cycle>, cycle]");
    drop(q);
    collect_garbage();
    assert!(weak.upgrade().is_none());
}

fn check_unique(input: Vec<Value>) {
    let mut expected = Vec::new();
    for value in &input {
        if !expected.contains(value) {
            expected.push(value.clone());
        }
    }
    let values = array(input.clone());
    let distinct = unique(values.clone());
    assert!(distinct.elements() == expected);
    assert!(values.elements() == input);
}

#[test]
fn distinct_keys_preserve_order_across_thresholds_and_mixed_types() {
    for n in [0, 1, 15, 16, 17, 31, 32, 33, 128, 4173] {
        for groups in [1, 4, 7, 8, 9, 41] {
            check_unique((0..n).map(|i| Value::Int(i % groups)).collect());
            check_unique(
                (0..n)
                    .map(|i| Value::Text(format!("أ🌎{}", i % groups).into()))
                    .collect(),
            );
        }
    }
    let mut irregular = [7, 3, 7, 2, 1, 4, 6, 5, 0, 0, 2, 6, 1, 4, 7].repeat(32);
    check_unique(irregular.iter().copied().map(Value::Int).collect());
    irregular.extend([8, 0, 8, 9, 4]);
    check_unique(irregular.into_iter().map(Value::Int).collect());
    let a = object(vec![]);
    let b = object(vec![]);
    let mut mixed: Vec<_> = (0..64)
        .map(|i| Value::Text(format!("id-{i}").into()))
        .collect();
    mixed.extend([
        Value::Int(1),
        Value::Float(Float(1.0)),
        a.clone().into(),
        b.into(),
        a.into(),
    ]);
    check_unique(mixed);
    let mut nums: Vec<_> = (0..64).map(Value::Int).collect();
    nums.extend([
        Value::Float(Float(1.0)),
        Value::Float(Float(-0.0)),
        Value::Int(3),
    ]);
    check_unique(nums);
}

#[test]
fn repeated_prefix_can_diverge_after_hash_promotion() {
    let mut input: Vec<_> = (0..48)
        .map(|i| Value::Text(format!("key-{i}").into()))
        .collect();
    input.extend_from_within(0..24);
    input.push(Value::Text("new".into()));
    input.extend_from_within(25..48);
    input.extend_from_within(0..48);
    check_unique(input.clone());
    input.push(Value::Int(1));
    check_unique(input);
}

#[test]
fn split_preserves_empty_fields_and_separator_boundaries() {
    for (text, separator) in [
        ("", ","),
        (",é,,🌎,", ","),
        ("a\r\n南\n\n", "\n"),
        ("éأaéé", "é"),
        ("ab::::cd::", "::"),
        ("🌎a🪐🌎a", "🌎a"),
        ("a\0b\0", "\0"),
    ] {
        let actual = kyna_runtime::text_split(text.into(), separator.into());
        let expected: Vec<_> = text
            .split(separator)
            .map(|s| Value::Text(s.into()))
            .collect();
        assert!(actual.elements() == expected);
    }
}

#[test]
fn uniform_prefix_stops_at_a_new_key_or_a_different_type() {
    let mut values = vec![Value::Text("same".into()); 4096];
    check_unique(values.clone());
    values.push(Value::Int(1));
    check_unique(values.clone());
    values.pop();
    values.push(Value::Text("other".into()));
    check_unique(values);
}

#[test]
fn unique_finds_a_new_key_after_queue_wrap() {
    let queue = array(vec![Value::Int(3); 64]);
    for _ in 0..32 {
        dequeue(queue.clone());
        push(queue.clone(), Value::Int(3));
    }
    assert!(unique(queue.clone()).elements() == vec![Value::Int(3)]);
    dequeue(queue.clone());
    push(queue.clone(), Value::Int(4));
    assert!(unique(queue).elements() == vec![Value::Int(3), Value::Int(4)]);
}
