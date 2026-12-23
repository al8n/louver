//! Programs that must not compile, and faults that a test must see.
//!
//! A case stands in an integration test, `<crate>/tests/<file>.rs`, behind `#[cfg(case_x)]` and
//! beside lines that compile. The file's header says how it fails: by a code, by words of the
//! message, or by both. A fault compiles, and then a test of the file has to fail.
//!
//! ```text
//! //! case_x: E0277, "this type's operators do not include an order"
//! //! fault_y: fails when run
//! ```

use std::{
  collections::BTreeSet,
  env, fs, io,
  path::{Path, PathBuf},
  process::Command,
};

/// One line of a header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case {
  /// The name that `cfg` is given.
  pub name: String,
  /// How it fails.
  pub fails: Fails,
}

/// How a case fails.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fails {
  /// It does not compile.
  Compiling {
    /// The error's code, `E0277`.
    code: Option<String>,
    /// Words that the message has.
    words: Option<String>,
  },
  /// It compiles, and a test fails.
  Running,
}

/// What [`check`] found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
  /// How many cases were tried.
  pub cases: usize,
  /// Every case that did not fail as its header says, and every header that does not fit its file.
  pub wrong: Vec<String>,
}

/// Reads a file's header, and holds it against the names that the file uses.
pub fn cases(source: &str) -> Result<Vec<Case>, String> {
  let is_mark = |w: &&str| w.starts_with("case_") || w.starts_with("fault_");
  let mut found = Vec::new();
  for line in source
    .lines()
    .filter_map(|l| l.strip_prefix("//! "))
    .filter(is_mark)
  {
    let silent = || format!("`{line}` does not say how it fails");
    let (name, how) = line.split_once(": ").ok_or_else(silent)?;
    let words = how
      .split_once('"')
      .and_then(|h| h.1.rsplit_once('"'))
      .map(|w| w.0.to_owned());
    let words = words.filter(|w| !w.is_empty());
    let is_code = |c: &&str| c.len() == 5 && c.starts_with('E');
    let code = how
      .split([',', ' '])
      .next()
      .filter(is_code)
      .map(str::to_owned);
    let fails = match (name.starts_with("fault_"), how == "fails when run") {
      (true, true) => Fails::Running,
      (false, false) if code.is_some() || words.is_some() => Fails::Compiling { code, words },
      _ => return Err(silent()),
    };
    found.push(Case {
      name: name.to_owned(),
      fails,
    });
  }
  let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
  let code = source.lines().filter(|l| !l.starts_with("//!"));
  let used: BTreeSet<&str> = code
    .flat_map(|l| l.split(|c: char| !is_word(c)))
    .filter(is_mark)
    .collect();
  let said: BTreeSet<&str> = found.iter().map(|c| &*c.name).collect();
  if said.len() < found.len() {
    return Err("the header names a case twice".into());
  }
  match said.symmetric_difference(&used).next() {
    Some(name) if used.contains(name) => Err(format!("the header does not name `{name}`")),
    Some(name) => Err(format!("no line stands behind `{name}`")),
    None => Ok(found),
  }
}

/// Whether the compiler's answer is the one that the header names.
pub fn judge(case: &Case, compiled: bool, said: &str) -> Result<(), String> {
  let Fails::Compiling { code, words } = &case.fails else {
    return if compiled {
      Ok(())
    } else {
      Err(format!("a fault has to compile:\n{said}"))
    };
  };
  if compiled {
    return Err("it compiles".into());
  }
  if let Some(code) = code
    .as_ref()
    .filter(|c| !said.contains(&format!("error[{c}]")))
  {
    return Err(format!("the error is not {code}:\n{said}"));
  }
  match words.as_ref().filter(|w| !said.contains(w.as_str())) {
    Some(words) => Err(format!("the message has no \"{words}\":\n{said}")),
    None => Ok(()),
  }
}

/// Tries every case of every crate in the folder.
///
/// Cargo passes a `--cfg` to the one file that it is meant for, and to none of its dependencies.
pub fn check(workspace: &Path) -> io::Result<Report> {
  let mut report = Report::default();
  for package in sorted(workspace)? {
    let tests = package.join("tests");
    if !tests.is_dir() {
      continue;
    }
    for file in sorted(&tests)?
      .iter()
      .filter(|f| f.extension().is_some_and(|e| e == "rs"))
    {
      check_file(workspace, &last(&package), file, &mut report)?;
    }
  }
  Ok(report)
}

fn check_file(root: &Path, package: &str, file: &Path, report: &mut Report) -> io::Result<()> {
  let name = last(&file.with_extension(""));
  let mut wrong = |case: &str, why| {
    report
      .wrong
      .push(format!("{package}/tests/{name}.rs, {case}: {why}"))
  };
  let cases = match cases(&fs::read_to_string(file)?) {
    Ok(cases) if cases.is_empty() => return Ok(()),
    Ok(cases) => cases,
    Err(why) => {
      wrong("its header", why);
      return Ok(());
    }
  };
  let plain = build(root, package, &name, None)?;
  if !plain.compiled {
    wrong(
      "without a case",
      format!("it does not compile:\n{}", plain.said),
    );
    return Ok(());
  }
  for case in &cases {
    report.cases += 1;
    let built = build(root, package, &name, Some(case))?;
    if let Err(why) = judge(case, built.compiled, &built.said) {
      wrong(&case.name, why);
    } else if case.fails == Fails::Running {
      let Some(program) = built.program else {
        wrong(&case.name, "cargo names no program".into());
        continue;
      };
      if Command::new(program)
        .current_dir(root.join(package))
        .output()?
        .status
        .success()
      {
        wrong(&case.name, "every test passes".into());
      }
    }
  }
  Ok(())
}

fn sorted(folder: &Path) -> io::Result<Vec<PathBuf>> {
  let mut all = fs::read_dir(folder)?
    .map(|e| Ok(e?.path()))
    .collect::<io::Result<Vec<_>>>()?;
  all.sort();
  Ok(all)
}

fn last(path: &Path) -> String {
  path
    .file_name()
    .unwrap_or_default()
    .to_string_lossy()
    .into_owned()
}

struct Built {
  compiled: bool,
  said: String,
  program: Option<PathBuf>,
}

/// Its folder is not the one of the `cargo test` that calls this, whose lock it would wait for.
fn build(root: &Path, package: &str, file: &str, case: Option<&Case>) -> io::Result<Built> {
  let target = env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
  let mut cargo = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
  // A header's words are compared with plain text, and colour splits what the compiler highlights.
  cargo.env("CARGO_TERM_COLOR", "never");
  cargo
    .current_dir(root)
    .args(["rustc", "--package", package, "--test", file]);
  cargo.args([
    "--all-features",
    "--message-format=json-render-diagnostics",
    "--target-dir",
  ]);
  cargo.arg(target.join("cases"));
  if case.is_some_and(|c| c.fails == Fails::Running) {
    cargo.arg("--release");
  }
  if let Some(case) = case {
    cargo.args(["--", "--cfg", &case.name]);
  }
  let out = cargo.output()?;
  let of_file = format!("\"name\":\"{file}\"");
  let program = |line: &str| {
    let (_, rest) = line.split_once("\"executable\":\"")?;
    Some(PathBuf::from(rest.split_once('"')?.0))
  };
  let artifacts = String::from_utf8_lossy(&out.stdout);
  Ok(Built {
    compiled: out.status.success(),
    said: String::from_utf8_lossy(&out.stderr).into_owned(),
    program: artifacts
      .lines()
      .filter(|l| l.contains(&of_file))
      .find_map(program),
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  fn case(name: &str, code: Option<&str>, words: Option<&str>) -> Case {
    let (code, words) = (code.map(Into::into), words.map(Into::into));
    Case {
      name: name.into(),
      fails: Fails::Compiling { code, words },
    }
  }

  #[test]
  fn a_header_says_how_each_case_fails() {
    let file = r#"//! A file.
//!
//! case_a: E0277, "no `x`, "y" here"
//! case_b: E0308
//! case_c: "words alone"
//! fault_d: fails when run
#[cfg(case_a)] x!();
#[cfg(any(case_b, case_c))] x!();
if cfg!(not(fault_d)) {}
"#;
    let want = [
      case("case_a", Some("E0277"), Some("no `x`, \"y\" here")),
      case("case_b", Some("E0308"), None),
      case("case_c", None, Some("words alone")),
      Case {
        name: "fault_d".into(),
        fails: Fails::Running,
      },
    ];
    assert_eq!(cases(file), Ok(want.into()));
    assert_eq!(cases("//! No case.\nfn every_case_() {}\n"), Ok(vec![]));
  }

  #[test]
  fn a_header_that_does_not_fit_its_file_is_refused() {
    let why = |file: &str| cases(file).unwrap_err();
    let used = "#[cfg(case_a)] x!();\n";
    assert_eq!(why("//! case_a: E0277\n"), "no line stands behind `case_a`");
    assert_eq!(why(used), "the header does not name `case_a`");
    let twice = format!("//! case_a: E0277\n//! case_a: E0308\n{used}");
    assert_eq!(why(&twice), "the header names a case twice");
    for line in [
      "case_a",
      "case_a: fails when run",
      "case_a: it fails",
      "case_a: \"\"",
      "fault_a: E0277",
      "fault_a: fails",
    ] {
      let file = format!("//! {line}\n{used}#[cfg(fault_a)] x!();\n");
      assert_eq!(why(&file), format!("`{line}` does not say how it fails"));
    }
  }

  #[test]
  fn a_case_that_fails_in_another_way_is_told() {
    let said = "error[E0277]: no order here\n --> a.rs";
    let both = case("case_a", Some("E0277"), Some("no order"));
    assert_eq!(judge(&both, false, said), Ok(()));
    assert_eq!(judge(&both, true, ""), Err("it compiles".into()));
    let another = judge(&case("case_a", Some("E0308"), None), false, said);
    assert_eq!(another, Err(format!("the error is not E0308:\n{said}")));
    let other_words = judge(&case("case_a", None, Some("no equality")), false, said);
    assert_eq!(
      other_words,
      Err(format!("the message has no \"no equality\":\n{said}"))
    );
    let fault = Case {
      name: "fault_a".into(),
      fails: Fails::Running,
    };
    assert_eq!(judge(&fault, true, ""), Ok(()));
    assert_eq!(
      judge(&fault, false, said),
      Err(format!("a fault has to compile:\n{said}"))
    );
  }
}
