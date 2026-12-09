use assert_cmd::cargo::cargo_bin_cmd;

fn expected_stdout() -> String {
    format!(
        "git-add-lines \nversion: {}\nrevision: {}\nbuild-time: {}\n",
        env!("CARGO_PKG_VERSION"),
        env!("REVISION"),
        env!("BUILD_TIME"),
    )
}

fn assert_version_output(argument: &str) {
    let expected = expected_stdout();
    cargo_bin_cmd!("git-add-lines")
        .arg(argument)
        .assert()
        .success()
        .stdout(expected);
}

#[test]
fn command_shows_build_metadata() {
    assert_version_output("version");
}

#[test]
fn long_flag_matches_command() {
    assert_version_output("--version");
}

#[test]
fn short_flag_matches_command() {
    assert_version_output("-V");
}
