use super::*;
use crate::fixture::entities::*;

/// One of each, for the tests of several modules.
impl Use {
  pub(crate) const SOME: [Self; 4] = [
    Self::Test(TestUse {
      op: Op::In,
      negated: false,
      folded: false,
    }),
    Self::Inside(InsideUse {
      by: Quant::Any,
      negated: true,
    }),
    Self::Order,
    Self::Cursor(CursorUse { hidden: true }),
  ];
  pub(crate) const FOLDED: Self = Self::Test(TestUse {
    op: Op::Infix,
    negated: true,
    folded: true,
  });
}

#[test]
fn a_policy_without_a_word_refuses_what_is_restricted() {
  struct Silent;
  impl Policy for Silent {}
  /// A list of what is allowed.
  struct Listed;
  impl Policy for Listed {
    fn check(&self, field: &FieldRef<'_>, usage: Use) -> Verdict {
      match (field.of(), field.name(), usage) {
        ("Issue", "tenant", Use::Test(test)) if test.op() == Op::In => Verdict::Allow,
        _ => Verdict::Refuse,
      }
    }
  }
  let via = [FieldPath::new(Meta::of::<Project>(), Project::ISSUES.at())];
  let issue = Meta::of::<Issue>();
  let open = FieldRef::open(issue, "tenant", &via);
  let restricted = FieldRef::restricted(issue, "tenant", &via);
  for usage in Use::SOME {
    assert_eq!(Silent.check(&open, usage), Verdict::Allow);
    assert_eq!(Silent.check(&restricted, usage), Verdict::Refuse);
    let test = usage.is_test();
    let want = if test {
      Verdict::Allow
    } else {
      Verdict::Refuse
    };
    assert_eq!(Listed.check(&restricted, usage), want);
  }
  let said = |field: FieldRef<'_>| (field.is_restricted(), field.via().to_vec());
  assert_eq!(said(open), (false, via.to_vec()));
  assert_eq!(said(restricted), (true, via.to_vec()));
}
