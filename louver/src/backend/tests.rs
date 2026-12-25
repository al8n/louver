use super::*;
use crate::{Meta, fixture::entities::*};

#[test]
fn a_backend_promises_no_index_by_itself() {
  struct Plain;
  impl Profile for Plain {
    fn answers(&self, _: FieldPath, usage: Use) -> Answer {
      match usage {
        Use::Order => Answer::Refused(Reason::Order),
        _ => Answer::Exact,
      }
    }

    fn far(&self, _: FieldPath) -> Box<dyn Profile + '_> {
      Box::new(Self)
    }
  }
  let project = FieldPath::new(Meta::of::<Issue>(), Issue::PROJECT.at());
  let far = Plain.far(project);
  assert!(!far.is_indexed(project));
  let said = Use::SOME.map(|usage| far.answers(project, usage) == Answer::Exact);
  assert_eq!(said, [true, true, false, true]);
}
