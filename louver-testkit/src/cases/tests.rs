use super::*;

fn case(name: &str, code: Option<&str>, words: Option<&str>) -> Case {
  let (code, words) = (code.map(Into::into), words.map(Into::into));
  Case::new(name, Fails::Compiling(FailsCompiling::new(code, words)))
}

#[test]
fn a_header_says_how_each_case_fails() {
  let file = r#"//! A file.
//!
//! case_a: E0277, "no `x`, "y" here"
//! case_b: E0308
//! case_c: "words alone"
//! fault_d: fails when run
#[cfg(case_a)] x!();
#[cfg(any(case_b, case_c))] x!();
if cfg!(not(fault_d)) {}
"#;
  let want = [
    case("case_a", Some("E0277"), Some("no `x`, \"y\" here")),
    case("case_b", Some("E0308"), None),
    case("case_c", None, Some("words alone")),
    Case::new("fault_d", Fails::Running),
  ];
  assert_eq!(cases(file), Ok(want.into()));
  assert_eq!(cases("//! No case.\nfn every_case_() {}\n"), Ok(vec![]));
}

#[test]
fn a_header_that_does_not_fit_its_file_is_refused() {
  let why = |file: &str| cases(file).unwrap_err();
  let used = "#[cfg(case_a)] x!();\n";
  assert_eq!(why("//! case_a: E0277\n"), "no line stands behind `case_a`");
  assert_eq!(why(used), "the header does not name `case_a`");
  let twice = format!("//! case_a: E0277\n//! case_a: E0308\n{used}");
  assert_eq!(why(&twice), "the header names a case twice");
  for line in [
    "case_a",
    "case_a: fails when run",
    "case_a: it fails",
    "case_a: \"\"",
    "fault_a: E0277",
    "fault_a: fails",
  ] {
    let file = format!("//! {line}\n{used}#[cfg(fault_a)] x!();\n");
    assert_eq!(why(&file), format!("`{line}` does not say how it fails"));
  }
}

#[test]
fn a_case_that_fails_in_another_way_is_told() {
  let said = "error[E0277]: no order here\n --> a.rs";
  let both = case("case_a", Some("E0277"), Some("no order"));
  assert_eq!(judge(&both, false, said), Ok(()));
  assert_eq!(judge(&both, true, ""), Err("it compiles".into()));
  let another = judge(&case("case_a", Some("E0308"), None), false, said);
  assert_eq!(another, Err(format!("the error is not E0308:\n{said}")));
  let other_words = judge(&case("case_a", None, Some("no equality")), false, said);
  assert_eq!(
    other_words,
    Err(format!("the message has no \"no equality\":\n{said}"))
  );
  let fault = Case::new("fault_a", Fails::Running);
  assert_eq!(judge(&fault, true, ""), Ok(()));
  assert_eq!(
    judge(&fault, false, said),
    Err(format!("a fault has to compile:\n{said}"))
  );
}
