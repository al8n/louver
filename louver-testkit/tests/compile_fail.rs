//! Every program of this workspace that must not compile, and every fault that a test must see.

use louver_testkit::cases;
use std::path::Path;

#[test]
#[ignore = "calls cargo for each case"]
fn every_case_fails_as_its_header_says() {
  let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
  let report = cases::check(workspace).unwrap();
  assert!(report.wrong().is_empty(), "{}", report.wrong().join("\n\n"));
  assert!(report.cases() > 0, "no case was found");
  println!("{} cases, each fails as its header says", report.cases());
}
