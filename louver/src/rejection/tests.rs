use super::*;
use crate::{Steps, fixture::entities::*};
use std::{collections::BTreeSet, format, string::String, vec::Vec};

#[test]
fn a_refusal_names_the_member_and_the_way_out() {
  let of = Meta::of::<Issue>();
  let field = FieldPath::new(of, Issue::TITLE.at());
  let [test, ..] = Use::SOME;
  let ask = Some(Ask::NotIn);
  let said = [
    (
      Rejection::Unknown(UnknownRejection {
        field: FieldPath::new(of, Steps::NONE),
      }),
      "`Issue` has no member or relation of that name",
    ),
    (
      Rejection::Unknown(UnknownRejection { field }),
      "`Issue.title` has no operator of that name",
    ),
    (
      Rejection::Null(NullRejection { field, ask }),
      "`Issue.title`, `notIn`: no null here. Leave it out for no condition; write `isNull: true` to ask for null",
    ),
    (
      Rejection::Null(NullRejection { field, ask: None }),
      "`Issue.title`: no null here. Leave it out for no condition; write `isNull: true` to ask for null",
    ),
    (
      Rejection::Operand(OperandRejection {
        field,
        ask,
        why: BadValue::Range,
      }),
      "`Issue.title`, `notIn`: outside what the type holds",
    ),
    (
      Rejection::Unstorable(UnstorableRejection {
        field,
        of: "state",
        number: Some(7),
      }),
      "`Issue.title`: `state` is stored by name, and its unknown value 7 has none",
    ),
    (
      Rejection::Unstorable(UnstorableRejection {
        field,
        of: "state",
        number: None,
      }),
      "`Issue.title`: `state` is stored by name, and its unknown value has none",
    ),
    (
      Rejection::Unfolded(UnfoldedRejection {
        field,
        ask: Ask::Lt,
      }),
      "`Issue.title`: `asciiCi` cannot stand beside `lt`",
    ),
    (
      Rejection::NullPlace(NullPlaceRejection { field }),
      "`Issue.title`: a client does not say where its nulls sort",
    ),
    (
      Rejection::UndeclaredBits(UndeclaredBitsRejection { field }),
      "`Issue.title`: a bit that its type does not declare",
    ),
    (
      Rejection::ReversedRange(ReversedRangeRejection { field }),
      "`Issue.title`: the range ends before it starts",
    ),
    (
      Rejection::Pattern(PatternRejection { field }),
      "`Issue.title`: no regular expression, or one too large",
    ),
    (
      Rejection::Refused(RefusedRejection { field, usage: test }),
      "`Issue.title` may not be asked for equality",
    ),
    (
      Rejection::Refused(RefusedRejection {
        field,
        usage: Use::FOLDED,
      }),
      "`Issue.title` may not be asked for a search inside a text in any case",
    ),
    (
      Rejection::over(Limit::Items),
      "more than 65536 items in a list",
    ),
    (
      Rejection::UnsaidNulls(UnsaidNullsRejection { field }),
      "`Issue.title` can be null: say `nulls_first()` or `nulls_last()` to sort by it",
    ),
    (
      Rejection::NoLargest(NoLargestRejection { field }),
      "`Issue.title` states no longest value, which a page token needs: give the member a `max`",
    ),
    (
      Rejection::TooLong(TooLongRejection {
        largest: 9,
        limit: 8,
      }),
      "a page token of this order can take 9 bytes, and 8 are allowed: sort by a shorter member, or state a smaller `max`",
    ),
    (
      Rejection::Paging(PagingRejection { why: "no rows" }),
      "no such page: no rows",
    ),
    (
      Rejection::Token(TokenFault::Cut),
      "the page token is refused: it ends too early",
    ),
    (
      Rejection::NoGuard(NoGuardRejection { of }),
      "`Issue` is guarded, and this query has no guard for it: give it one by `guard(&by)`",
    ),
    (
      Rejection::OtherContext(OtherContextRejection { of }),
      "the guard of `Issue` is made from a context of another type than this query's",
    ),
    (Rejection::OtherQuery, "this is a part of another query"),
    (Rejection::OutOfMemory, "no memory was left for it"),
    (
      Rejection::NotThisEntity(NotThisEntityRejection {
        want: of,
        got: Meta::of::<User>(),
      }),
      "this leads to `Issue` and not to `User`",
    ),
    (
      Rejection::NullUnderNot(NullUnderNotRejection { field }),
      "`Issue.title` can be null, and rows would be lost under `not`: add `is_present()` or `is_null()`",
    ),
    (
      Rejection::NeedsRows(NeedsRowsRejection { field }),
      "the rows of `Issue.title` are needed, and are not here",
    ),
    (
      Rejection::NotOne(NotOneRejection { field }),
      "`Issue.title` leads to many values, and one is wanted: ask through `any`, `all` or `count`",
    ),
    (
      Rejection::Unanswered(UnansweredRejection {
        field,
        usage: Use::Order,
        reason: Reason::Other("it sleeps"),
      }),
      "the backend does not answer a sort on `Issue.title`: it sleeps",
    ),
    (
      Rejection::NotYet(NotYetRejection { what: "this" }),
      "this version of louver does not answer this yet",
    ),
  ];
  for (why, want) in said {
    assert_eq!(format!("{why}"), want);
  }
}

/// The words of the inputs are said twice, here and in `louver_model`: this holds them together.
#[test]
fn an_operator_is_named_as_the_inputs_name_it() {
  let inputs = louver_model::inputs()
    .iter()
    .flat_map(|input| input.fields());
  let groups = ["and", "or", "not"];
  let named: BTreeSet<String> = inputs
    .map(|field| field.wire())
    .chain(groups)
    .map(String::from)
    .collect();
  let asks: Vec<String> = Ask::ALL.iter().map(|ask| format!("{ask}")).collect();
  assert_eq!(asks.len(), named.len());
  assert_eq!(asks.into_iter().collect::<BTreeSet<_>>(), named);
}

/// It is the server's matter that no memory was left, and no fault of the value.
#[test]
fn a_value_that_had_no_room_is_no_bad_operand() {
  let field = FieldPath::new(Meta::of::<Issue>(), Issue::TITLE.at());
  let of = |why| Rejection::operand(field, Some(Ask::Eq), why);
  assert_eq!(of(BadValue::OutOfMemory), Rejection::OutOfMemory);
  assert_eq!(
    format!("{}", of(BadValue::Range)),
    "`Issue.title`, `eq`: outside what the type holds"
  );
}
