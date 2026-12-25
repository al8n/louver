use super::*;
use crate::{Lift, Request, Scalar, SortKey, Wanted, fixture::entities::*};
use std::{format, string::String, sync::Arc, vec, vec::Vec};

/// A service checks in one task and reads in another, whatever its entity is made of.
#[test]
fn a_request_and_its_plan_go_to_another_thread() {
  fn of<T: Clone + Send + Sync + 'static>() {}
  type Raw = *const u8;
  of::<Request<Raw>>();
  of::<SortKey<Raw>>();
  of::<Wanted<Raw>>();
  of::<Plan>();
  of::<Rejection>();
}

/// So does one in a memory that threads may share.
#[test]
fn a_request_in_shared_memory_and_its_plan_go_there_too() {
  fn of<T: Clone + Send + Sync + 'static>() {}
  of::<Request<*const u8, Arc<Global>>>();
  of::<Plan<Arc<Global>>>();
}

#[test]
fn a_query_keeps_a_copy_of_its_context() {
  let first = Context::new(Viewer { tenant: 7 }).unwrap();
  let copy = first.clone();
  drop(first);
  assert_eq!(copy.get().downcast_ref(), Some(&Viewer { tenant: 7 }));
  assert!(copy.get().downcast_ref::<i64>().is_none());
  let said = [By::default(), By::Context(copy), By::Waived("a job")].map(|by| format!("{by:?}"));
  assert_eq!(said, ["Unsaid", "Context(..)", "Waived(\"a job\")"]);
}

fn number(n: i64) -> Operand {
  Operand::keep(i64::lower(&n).into(), &Global).unwrap()
}

fn int(v: ValueRef<'_>) -> i64 {
  i64::lift(v).unwrap()
}

fn keys<E>(r: Request<E>) -> Option<KeyList> {
  r.into_asked().ok().unwrap().into_keys()
}

/// So many tests, to tell one tree from another.
fn tree(n: i64) -> Tree {
  let test = |n: u32| {
    Node::Test(Test {
      subject: Subject::Member(Issue::NO.at()),
      op: Op::In,
      negated: false,
      folded: false,
      ends: (Bound::Unbounded, Bound::Unbounded),
      operands: n..n + 1,
    })
  };
  Tree {
    nodes: (0..n as u32).map(test).collect(),
    members: vec![],
    operands: (0..n).map(number).collect(),
  }
}

fn plan() -> Plan {
  let of = Meta::of::<Issue>();
  Plan {
    meta: of,
    links: vec![Reach::new(of, Issue::PROJECT.at()).unwrap()],
    by: By::Waived("why"),
    guards: Guards {
      entries: vec![
        Entry {
          of,
          guard: Ok(tree(1)),
        },
        Entry {
          of: Meta::of::<Project>(),
          guard: Err("why"),
        },
      ],
    },
    scope: tree(2),
    filter: tree(3),
    keys: None,
    order: Order::default(),
    seek: None,
    take: Take::first(9),
    with: vec![],
  }
}

#[test]
fn a_plan_gives_each_part_and_the_guards_first() {
  let said = |plan: &Plan| -> Vec<String> {
    let part = plan.parts().unwrap().map(|part| match part {
      Part::Guard(part) => {
        let guard = match part.guard() {
          Guard::By(tree) => format!("{}", tree.nodes().len()),
          Guard::Waived(why) => why.into(),
          Guard::None => "none".into(),
        };
        format!("{} {guard}", part.of().name())
      }
      Part::Scope(tree) => format!("scope {}", tree.nodes().len()),
      Part::Filter(tree) => format!("filter {}", tree.nodes().len()),
      Part::Keys(keys) => format!("keys {}", keys.len()),
      Part::Seek(seek) => format!("seek {}", seek.tests().nodes().len()),
      Part::Order(order) => format!("order {}", order.keys().len()),
      Part::With(with) => format!("with {}", with.len()),
    });
    part.collect()
  };
  let mut plan = plan();
  let short = [
    "Issue 1",
    "Project why",
    "scope 2",
    "filter 3",
    "order 0",
    "with 0",
  ];
  assert_eq!(said(&plan), short);
  let reached = Reached {
    route: Route::new(&[0]).unwrap(),
    at: Project::NAME.at(),
    nullable: true,
  };
  plan.keys = keys(Request::<Issue>::by_ids(&[(1, 2), (3, 4)]));
  plan.seek = Some(Seek {
    from: Position { values: vec![] },
    tests: tree(4),
  });
  plan.with = vec![reached; 5];
  plan.order.keys = vec![
    OrderKey {
      member: reached,
      meta: &Meta::of::<Project>().members()[2],
      descending: true,
      nulls: NullPlace::Last,
    };
    6
  ];
  assert_eq!(
    said(&plan),
    [
      "Issue 1",
      "Project why",
      "scope 2",
      "filter 3",
      "keys 2",
      "seek 4",
      "order 6",
      "with 5"
    ]
  );
  let own = (plan.meta().name(), plan.links().len(), plan.take().size());
  assert_eq!(own, ("Issue", 1, Some(9)));
  assert!(matches!(plan.by(), By::Waived("why")));
  let key = &plan.order.keys()[0];
  assert_eq!(
    (
      key.member().route(),
      key.member().at(),
      key.member().is_nullable()
    ),
    (&[0][..], Project::NAME.at(), true)
  );
  assert_eq!(
    (key.meta().name(), key.is_descending(), key.nulls()),
    ("name", true, NullPlace::Last)
  );
}

#[test]
fn an_entity_whose_guard_was_left_out_is_an_error() {
  let plan = plan();
  let of = |of| plan.guards().of(of);
  let issue: &'static Meta = Box::leak(Box::new(Meta::of::<Issue>().again()));
  assert!(matches!(of(issue), Ok(Guard::By(tree)) if tree.nodes().len() == 1));
  assert!(matches!(
    of(Meta::of::<Project>()),
    Ok(Guard::Waived("why"))
  ));
  assert!(matches!(of(Meta::of::<Label>()), Ok(Guard::None)));
  let user = Meta::of::<User>();
  assert_eq!(
    of(user).err(),
    Some(Rejection::NoGuard(NoGuardRejection::new(user)))
  );
}

/// One that was lost on its way must not let every row pass.
#[test]
fn a_guard_that_says_nothing_is_an_error() {
  let issue = Meta::of::<Issue>();
  let of = |nodes| {
    let guard = Tree { nodes, ..tree(0) };
    let entries = vec![Entry {
      of: issue,
      guard: Ok(guard),
    }];
    let guards = Guards { entries };
    let plan = Plan { guards, ..plan() };
    let of = plan.guards().of(issue).map(|guard| format!("{guard:?}"));
    // whoever goes through the parts meets the same guard, or the same error
    let part = plan.parts().map(|mut parts| match parts.next() {
      Some(Part::Guard(part)) => format!("{:?}", part.guard()),
      other => format!("{other:?}"),
    });
    (of, part)
  };
  let every = Ok("By([Always])".into());
  assert_eq!(of(vec![Node::Always]), (every.clone(), every));
  let lost = Rejection::NoGuard(NoGuardRejection::new(issue));
  assert_eq!(of(vec![]), (Err(lost), Err(lost)));
}

#[test]
fn a_test_finds_its_own_operands() {
  let tree = tree(8);
  let (none, at) = (Bound::Unbounded, Issue::NO.at());
  let test = |ends, operands| Test {
    subject: Subject::Member(at),
    op: Op::Range,
    negated: true,
    folded: false,
    ends,
    operands,
  };
  let some = test((none, none), 1..4);
  assert_eq!(tree.operands(&some).map(int).collect::<Vec<_>>(), [1, 2, 3]);
  let said = (
    some.subject(),
    some.op(),
    some.is_negated(),
    some.is_folded(),
  );
  assert_eq!(said, (Subject::Member(at), Op::Range, true, false));
  let ends = |low, high| {
    let (low, high) = tree.ends(&test((low, high), 4..6));
    (low.map(int), high.map(int))
  };
  let (from, below) = (Bound::Included(4), Bound::Excluded(5));
  assert_eq!(
    ends(from, below),
    (from.map(i64::from), below.map(i64::from))
  );
  assert_eq!(ends(none, from), (Bound::Unbounded, Bound::Included(4)));
  let tree = Tree {
    members: vec![at; 2],
    ..tree.clone()
  };
  let keys = Keys {
    members: 0..2,
    negated: true,
    operands: 2..6,
  };
  let sets = tree.keys(&keys).map(|key| key.map(int).collect::<Vec<_>>());
  assert_eq!(sets.collect::<Vec<_>>(), [[2, 3], [4, 5]]);
  assert_eq!((tree.members(&keys).len(), keys.is_negated()), (2, true));
}

#[test]
fn a_node_says_how_many_are_inside_it() {
  let each = Each {
    at: Issue::TIES.at(),
    by: Quant::All,
    negated: true,
    len: 3,
  };
  let related = Related {
    link: 5,
    by: Quant::Is,
    negated: false,
    len: 4,
  };
  assert_eq!(
    (each.at(), each.by(), each.is_negated()),
    (Issue::TIES.at(), Quant::All, true)
  );
  assert_eq!(
    (related.link(), related.by(), related.is_negated()),
    (5, Quant::Is, false)
  );
  let nodes = [
    (Node::Always, 0),
    (Node::Never, 0),
    (Node::And(Group { len: 1 }), 1),
    (Node::Or(Group { len: 2 }), 2),
    (Node::Each(each), 3),
    (Node::Related(related), 4),
    (tree(1).nodes.remove(0), 0),
  ];
  for (node, len) in nodes {
    assert_eq!((node.len(), node.is_empty()), (len, len == 0), "{node:?}");
  }
}

#[test]
fn nothing_that_keeps_a_value_prints_it() {
  let position = Position {
    values: vec![Some(number(777)), None],
  };
  let values: Vec<_> = position.values().map(|v| v.map(int)).collect();
  assert_eq!(values, [Some(777), None]);
  assert_eq!(format!("{position:?}"), "Position(2 values)");
  let keys = keys(Request::<User>::by_id(&777)).unwrap();
  assert_eq!(
    format!("{keys:?}"),
    "KeyList { members: [[Member(0)]], len: 1 }"
  );
  let plan = Plan {
    seek: Some(Seek {
      from: position,
      tests: tree(1),
    }),
    keys: Some(keys),
    ..plan()
  };
  assert_eq!(
    format!("{:?}", plan.seek.as_ref().unwrap().from()),
    "Position(2 values)"
  );
  assert!(!format!("{plan:?}").contains("777"));
}
