//! The model as another crate's generator uses it.
//!
//! case_a_member_by_a_literal: E0451
//! case_options_by_a_literal: E0451
//! case_every_sort_is_known: E0004
//! case_every_reason_is_known: E0004
#![cfg(any(feature = "std", feature = "alloc"))]
#![allow(unexpected_cfgs, dead_code)]

use louver_model::*;

fn sort(s: Sort) -> &'static str {
  match s {
    Sort::Entity(_) => "rows",
    Sort::Composite(_) => "a value",
    #[cfg(not(case_every_sort_is_known))]
    _ => "a later sort",
  }
}

fn why(e: &ModelError) -> bool {
  match e {
    ModelError::Twice(_) => true,
    #[cfg(not(case_every_reason_is_known))]
    _ => false,
  }
}

#[cfg(case_a_member_by_a_literal)]
fn literal(m: Member) -> Member {
  Member { max: Some(1), ..m }
}

#[cfg(case_options_by_a_literal)]
fn literal() -> Options {
  Options {
    private: true,
    ..Default::default()
  }
}

#[test]
fn a_generator_makes_a_model_and_asks_for_its_names() {
  let title = Member::new("title", "::std::string::String")
    .with_max(200)
    .with_asked(AskedAs::new("String", Shape::One(Ops::Textual)));
  let issue = Model::entity("Issue", "crate::rows", &["id"], Guarding::Guarded)
    .with_member(Member::new("id", "i64"))
    .with_member(title);
  assert_eq!(
    (issue.check(), issue.path(), sort(issue.definition().sort())),
    (Ok(()), "crate::rows::Issue".into(), "rows")
  );
  let options = Options::new().with_rename("Issue", Role::Filter, "FindIssues");
  let names = names(issue.definition(), &options);
  assert_eq!(
    (names.filter(), names.get(Role::Order), names.get(Role::Key)),
    (Some("FindIssues"), Some("IssueOrder"), None)
  );
  let Pick::Shared(shared) = pick(&issue.members()[1], &options) else {
    panic!("a text takes a shipped input");
  };
  assert_eq!(
    (shared.of(), shared.args()),
    ("Textual", &[Pick::Scalar("String".into())][..])
  );
  assert_eq!(key_type(&issue, &options).as_deref(), Some("i64"));
  let issue = issue.with_member(Member::new("title", "i64"));
  assert!(why(&issue.check().unwrap_err()));
}
