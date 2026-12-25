use super::*;
use crate::{Meta, fixture::entities::*};

#[test]
fn a_backend_promises_no_index_by_itself() {
  struct Plain;
  impl Profile for Plain {
    fn answers(&self, _: &[FieldPath], _: FieldPath, usage: Use) -> Answer {
      match usage {
        Use::Order => Answer::Refused(Reason::Order),
        _ => Answer::Exact,
      }
    }
  }
  let project = FieldPath::new(Meta::of::<Issue>(), Issue::PROJECT.at());
  assert!(!Plain.is_indexed(&[], project));
  let said = Use::SOME.map(|usage| Plain.answers(&[project], project, usage) == Answer::Exact);
  assert_eq!(said, [true, true, false, true]);
}
