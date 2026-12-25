use super::*;

#[test]
fn a_shape_says_what_its_layers_say() {
  fn of<S: Shape>() -> (ListKind, Option<KindName>, bool, bool) {
    let f = S::FACTS;
    (
      f.list(),
      f.kind(),
      f.is_keyed(),
      <S::Null as NullState>::NULLABLE,
    )
  }
  let (text, number) = (Some(KindName::Text), Some(KindName::Number));
  assert_eq!(of::<i64>(), (ListKind::No, number, true, false));
  assert_eq!(of::<Nullable<i64>>(), (ListKind::No, number, true, true));
  let list = |null| ListKind::List(ListOf::new(null));
  assert_eq!(of::<List<&str>>(), (list(false), text, false, false));
  assert_eq!(
    of::<List<Nullable<&str>>>(),
    (list(true), text, false, false)
  );
  let set = |null| ListKind::Set(SetOf::new(null));
  assert_eq!(of::<Set<i64>>(), (set(false), number, false, false));
  assert_eq!(
    of::<Set<Nullable<i64>>>(),
    (set(true), number, false, false)
  );
  assert_eq!(<List<i8> as Shape>::FACTS.holds(), <i8 as Scalar>::HOLDS);
}
