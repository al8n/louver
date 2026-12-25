use super::*;

#[test]
fn a_service_says_what_differs() {
  let s = Settings::default();
  assert_eq!(
    (*s.limits(), s.null_order(), s.page_size()),
    (Limits::untrusted(), NullOrder::Smallest, 50)
  );
  let other = s
    .with_limits(Limits::caps())
    .with_null_order(NullOrder::Last)
    .with_page_size(7);
  assert_eq!(
    (*other.limits(), other.null_order(), other.page_size()),
    (Limits::caps(), NullOrder::Last, 7)
  );
}
