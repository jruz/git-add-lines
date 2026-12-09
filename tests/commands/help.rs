use assert_cmd::cargo::cargo_bin_cmd;
use predicates as predicate;
use predicates::boolean::PredicateBooleanExt as _;

#[test]
fn describes_usage_and_commands() {
    let describes_usage =
        predicate::str::contains("Stage specific lines from a file by diff line number");
    let lists_version = predicate::str::contains("version  Show version and build metadata");
    let expected_stdout = describes_usage.and(lists_version);
    cargo_bin_cmd!("git-add-lines")
        .arg("--help")
        .assert()
        .success()
        .stdout(expected_stdout);
}
