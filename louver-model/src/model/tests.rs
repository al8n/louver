use super::*;
use crate::{Options, fixture::issue, names};
use std::string::ToString;

#[test]
fn a_wrong_model_is_told_by_name() {
  assert_eq!(issue().check(), Ok(()));
  let wrong = |f: &dyn Fn(&mut Model)| {
    let mut m = issue();
    f(&mut m);
    m.check().unwrap_err().to_string()
  };
  assert_eq!(
    wrong(&|m| m.guarding = Guarding::Anywhere),
    "`Issue`: an entity says `guarded` or `unguarded`, a composite says neither"
  );
  assert_eq!(
    wrong(&|m| m.key.push("title".into())),
    "`Issue`: its sort counts 1 parts of a key, and its key has 2"
  );
  assert_eq!(
    wrong(&|m| m.unique[0][0] = "nobody".into()),
    "`Issue` has no member `nobody`"
  );
  assert_eq!(
    wrong(&|m| m.relations[1].name = "title".into()),
    "`Issue.title` is there twice"
  );
  assert_eq!(
    wrong(&|m| m.members[0].name = "title".into()),
    "`Issue.title` is there twice"
  );
  assert_eq!(
    wrong(&|m| m.key[0] = "nobody".into()),
    "`Issue` has no member `nobody`"
  );
  assert_eq!(
    wrong(&|m| m.relations[0].tie = Tie::Reference(ReferenceTie::new(vec!["nobody".into()]))),
    "`Issue` has no member `nobody`"
  );
  assert_eq!(
    wrong(&|m| m.members[1].derived = vec!["nobody".into()]),
    "`Issue` has no member `nobody`"
  );
  assert_eq!(
    wrong(&|m| m.unique[0][0] = "title".into()),
    "`Issue`: `unique` names `title` twice"
  );
  assert_eq!(
    wrong(&|m| m.unique.push(vec![])),
    "`Issue`: a `unique` names at least one member"
  );
  assert_eq!(
    wrong(&|m| m.range = Some(("id".into(), "not".into()))),
    "`Issue`: only a composite has `range`, and this is an entity"
  );
  assert_eq!(
    wrong(&|m| m.relations[0].tie = Tie::Reference(ReferenceTie::new(vec![]))),
    "`Issue.project`: this relation has 1 to 8 pairs, and here are 0"
  );
  assert_eq!(
    wrong(&|m| m.relations[1].tie = Tie::Join(JoinTie::new(vec![Pair::new("id", "Issue::ID"); 10]))),
    "`Issue.beside`: this relation has 1 to 9 pairs, and here are 10"
  );
  assert_eq!(
    wrong(&|m| m.skipped = vec!["title".into()]),
    "`Issue`: the field `title` is skipped, and is a member too"
  );
  assert_eq!(
    wrong(&|m| m.members[1].name = "a\u{0}b".into()),
    "`Issue`: \"a\\0b\" is no name: a name is not empty and has no control character"
  );
  assert_eq!(
    wrong(&|m| m.was = vec![String::new()]),
    "`Issue`: \"\" is no name: a name is not empty and has no control character"
  );
  assert_eq!(
    wrong(&|m| {
      m.members[1].derived = vec!["not".into()];
      m.members[2].derived = vec!["id".into()]
    }),
    "`Issue.title` is derived from `not`, which is derived itself: name what that one follows from"
  );
  assert!(
    wrong(&|m| m.members[1].derived = vec!["title".into()])
      .starts_with("`Issue.title` is derived from `title`")
  );
  let path = |p: &[&str]| wrong(&|m| m.sort_by = vec![p.iter().map(|s| (*s).to_owned()).collect()]);
  let why = "such a path has 2 to 8 steps, and starts at a composite or at a relation to one";
  assert_eq!(
    path(&["project"]),
    format!("`Issue`: no client can sort by `project`: {why}")
  );
  assert_eq!(
    path(&["beside", "title"]),
    format!("`Issue`: no client can sort by `beside.title`: {why}")
  );
  assert_eq!(
    path(&["project", "a", "b", "c", "d", "e", "f", "g", "h"]),
    format!("`Issue`: no client can sort by `project.a.b.c.d.e.f.g.h`: {why}")
  );
  let mut nine = Model::entity(
    "Issue",
    "rows",
    &["a", "b", "c", "d", "e", "f", "g", "h", "i"],
    Guarding::Unguarded,
  );
  assert_eq!(
    nine.check().unwrap_err().to_string(),
    "`Issue`: a key has 1 to 8 parts, and this one has 9"
  );
  nine = Model::entity("Issue", "rows", &[], Guarding::Unguarded);
  assert_eq!(
    nine.check().unwrap_err().to_string(),
    "`Issue`: a key has 1 to 8 parts, and this one has 0"
  );
  let mut twice = Model::entity("Issue", "rows", &["id", "id"], Guarding::Unguarded);
  twice.members = issue().members;
  assert_eq!(
    twice.check().unwrap_err().to_string(),
    "`Issue`: `key` names `id` twice"
  );
}

#[test]
fn a_name_that_belongs_to_another_definition_is_a_name_too() {
  let wrong = |f: &dyn Fn(&mut Model)| {
    let mut m = issue();
    f(&mut m);
    m.check().unwrap_err().to_string()
  };
  let money = |name: &str| Shape::Composite(CompositeShape::new(name).with_asked(true));
  let empty = "`Issue`: \"\" is no name: a name is not empty and has no control character";
  assert_eq!(wrong(&|m| m.relations[0].to = String::new()), empty);
  assert_eq!(
    wrong(&|m| m.members[1].asked = Some(AskedAs::new("", Shape::One(Ops::Equal)))),
    empty
  );
  assert_eq!(
    wrong(&|m| m.members[1].asked = Some(AskedAs::new("Money", money("")))),
    empty
  );
  assert_eq!(
    wrong(&|m| {
      let shape = Shape::many(Shape::many_or_null(money("")));
      m.members[1].asked = Some(AskedAs::new("Money", shape))
    }),
    empty
  );
  assert_eq!(wrong(&|m| m.sort_by[0][1] = String::new()), empty);
  assert_eq!(
    wrong(&|m| m.relations[0].to = "a\u{0}b".into()),
    "`Issue`: \"a\\0b\" is no name: a name is not empty and has no control character"
  );
}

#[test]
fn a_part_of_the_key_is_never_null() {
  let null = Err("`Issue.id` is a part of the key, and may be null".to_owned());
  let check = |m: &Model| m.check().map_err(|e| e.to_string());
  let mut m = issue();
  m.members[0].asked = Some(AskedAs::or_null("Int", Shape::One(Ops::Ordered)));
  assert_eq!(check(&m), null);
  m = issue();
  m.members[0].words = Some(Words::Nullable(Box::new(Words::As("Id".into()))));
  assert_eq!(check(&m), null);
  m.members[0].words = Some(Words::As("Id".into()));
  assert_eq!(check(&m), Ok(()));
}

#[test]
fn a_field_is_read_by_one_member() {
  let mut m = issue();
  m.members[2].access = Access::Field("title".into());
  assert_eq!(
    m.check().unwrap_err().to_string(),
    "`Issue`: two members are read by the field `title`"
  );
  let methods = Access::Methods(MethodsAccess::new("title"));
  m.members[2].access = methods.clone();
  m.members[1].access = methods;
  assert_eq!(m.check(), Ok(()));
}

#[test]
fn a_composite_has_words_of_its_own() {
  let mut m = Model::composite("Stay", "rows");
  m.members = vec![Member::new("start", "Stamp"), Member::new("end", "Stamp")];
  m.range = Some(("start".into(), "end".into()));
  assert_eq!(m.check(), Ok(()));
  let wrong = |f: &dyn Fn(&mut Model)| {
    let mut m = m.clone();
    f(&mut m);
    m.check().unwrap_err().to_string()
  };
  assert_eq!(
    wrong(&|m| m.guarding = Guarding::Guarded),
    "`Stay`: an entity says `guarded` or `unguarded`, a composite says neither"
  );
  assert_eq!(
    wrong(&|m| m.key = vec!["start".into()]),
    "`Stay`: only an entity has `key`, and this is a composite"
  );
  assert_eq!(
    wrong(&|m| m.unique = vec![vec!["start".into()]]),
    "`Stay`: only an entity has `unique`, and this is a composite"
  );
  assert_eq!(
    wrong(&|m| m.revision = 1),
    "`Stay`: only an entity has `revision`, and this is a composite"
  );
  assert_eq!(
    wrong(&|m| m.range = Some(("start".into(), "start".into()))),
    "`Stay`: `range` names `start` twice"
  );
  let mut inside = m.clone();
  inside.guarding = Guarding::Inside("Viewer".into());
  assert_eq!(inside.check(), Ok(()));
}

#[test]
fn a_type_may_have_another_name_than_its_definition() {
  let mut m = issue();
  assert_eq!(m.path(), "rows::Issue");
  m.rust = Some("IssueRow".into());
  assert_eq!(
    (m.path(), names(&m.definition, &Options::new()).filter()),
    ("rows::IssueRow".into(), Some("IssueFilter"))
  );
  m.module = String::new();
  assert_eq!(m.path(), "IssueRow");
}

#[test]
fn a_wrong_enum_is_told_by_name() {
  let value = |variant: &str, number| {
    let mut v = EnumValue::new(variant);
    v.number = number;
    v
  };
  let state = |store, unknown: Option<&str>, values: &[(&str, Option<u32>)]| {
    let mut m = EnumModel::new(
      "State",
      "rows",
      values.iter().map(|v| value(v.0, v.1)).collect(),
    );
    m.store = store;
    m.unknown = unknown.map(|t| CatchAll::new("Other", t));
    m.check().map_err(|e| e.to_string())
  };
  let two = [("Todo", Some(1)), ("InReview", Some(2))];
  assert_eq!(EnumValue::new("InReview").name, "in_review");
  assert_eq!(
    [
      state(None, None, &two),
      state(Some(Store::Name), None, &two),
      state(Some(Store::Number), None, &two),
      state(Some(Store::Number), Some("u32"), &two),
      state(Some(Store::Name), Some("String"), &[("Todo", None)])
    ],
    [const { Ok(()) }; 5]
  );
  assert_eq!(
    state(None, Some("u32"), &two),
    Err(
      concat!(
        "`State` is open and does not say how it is stored. Write one of:\n",
        "  #[louver(store = number)]  an unknown value is stored, read and found; ",
        "the column holds numbers, and every variant states its own\n",
        "  #[louver(store = name)]    the column holds names; ",
        "an unknown value that has only a number cannot be written, and an unknown name cannot be read\n",
        "Changing it later converts the column. ",
        "`number` is the safer start for an enum that may grow."
      )
      .into()
    )
  );
  assert_eq!(
    state(
      Some(Store::Number),
      None,
      &[("Todo", Some(1)), ("Done", None)]
    ),
    Err("`State.done` has no number, and `State` is stored by number".into())
  );
  assert_eq!(
    state(None, None, &[("Todo", Some(1)), ("Done", Some(1))]),
    Err("`State` gives the number 1 twice".into())
  );
  assert_eq!(state(None, None, &[]), Err("`State` has no value".into()));
  assert_eq!(
    state(None, None, &[("Todo", None), ("todo", None)]),
    Err("`State.todo` is there twice".into())
  );
  let mut m = EnumModel::new("State", "", vec![value("Todo", None), value("Done", None)]);
  m.values[1].name = "TODO".into();
  assert_eq!(
    m.check().unwrap_err().to_string(),
    "`State`: `todo` and `TODO` differ in case alone, and an input may write a name in any case"
  );
  m.unknown = Some(CatchAll::new("Other", "String"));
  m.store = Some(Store::Name);
  assert_eq!((m.check(), m.path()), (Ok(()), "State".into()));
  m.values[1].name = "\0".into();
  assert_eq!(
    m.check().unwrap_err().to_string(),
    "`State`: \"\\0\" is no name: a name is not empty and has no control character"
  );
}
