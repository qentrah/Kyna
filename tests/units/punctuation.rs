mod unit;
use unit::punctuation;

#[test]
fn longest_token_wins() {
    for token in ["==", "!=", "<=", ">=", "&&", "||", "->", "=>", "::"] {
        let input = format!("{token}🙂");
        let (name, width) = punctuation(&input).unwrap();
        assert_eq!(width, 2);
        assert_eq!(name, format!("'{token}'"));
    }
}

#[test]
fn single_operators_and_nonoperators() {
    for c in "+-*/%!=<>|?.,:;(){}[]".chars() {
        assert_eq!(punctuation(&format!("{c}x")).unwrap().1, 1);
    }
    for s in ["", " ", "a", "猫", "&"] {
        assert_eq!(punctuation(s), None);
    }
}

#[cfg(not(test))]
fn main() {
    measure("longest match", 500000, 2, || {
        punctuation(std::hint::black_box("=>value")).unwrap().1
    });
}
#[cfg(not(test))]
include!("measure.rs");
