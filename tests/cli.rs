#[cfg(test)]
mod tests {
    use std::fs;
    use std::process::Command;

    use assert_cmd::cargo::cargo_bin_cmd;
    use predicates as predicate;
    use predicates::boolean::PredicateBooleanExt as _;
    use tempfile::TempDir;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn run_git(dir: &TempDir, args: &[&str]) -> Result<(), Box<dyn std::error::Error>> {
        let repo_path = dir.path();
        let output = Command::new("git")
            .args(args)
            .current_dir(repo_path)
            .output()?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let arguments = args.join(" ");
            let message = format!("git {arguments} failed: {stderr}");
            let error = message.into();
            return Err(error);
        }
        Ok(())
    }

    fn setup_git_repo() -> Result<TempDir, Box<dyn std::error::Error>> {
        let dir = TempDir::new()?;
        run_git(&dir, &["init"])?;
        run_git(&dir, &["config", "user.email", "test@test.com"])?;
        run_git(&dir, &["config", "user.name", "Test User"])?;
        run_git(&dir, &["config", "commit.gpgsign", "false"])?;
        Ok(dir)
    }

    fn create_and_commit_file(
        dir: &TempDir,
        filename: &str,
        content: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let file_path = dir.path().join(filename);
        fs::write(&file_path, content)?;
        run_git(dir, &["add", filename])?;
        run_git(dir, &["commit", "--message", "initial commit"])?;
        Ok(())
    }

    fn modify_file(dir: &TempDir, filename: &str, content: &str) -> Result<(), std::io::Error> {
        let file_path = dir.path().join(filename);
        fs::write(&file_path, content)?;
        Ok(())
    }

    fn get_staged_diff_content(dir: &TempDir) -> Result<String, Box<dyn std::error::Error>> {
        let repo_path = dir.path();
        let output = Command::new("git")
            .args(["diff", "--cached"])
            .current_dir(repo_path)
            .output()?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let message = format!("git diff --cached failed: {stderr}");
            let error = message.into();
            return Err(error);
        }
        let diff = String::from_utf8(output.stdout)?;
        Ok(diff)
    }

    fn assert_staged_contains(dir: &TempDir, expected: &str) -> TestResult {
        let staged = get_staged_diff_content(dir)?;
        if !staged.contains(expected) {
            let message =
                format!("expected staged diff to contain '{expected}'\n\nactual:\n{staged}");
            let error = message.into();
            return Err(error);
        }
        Ok(())
    }

    fn assert_staged_excludes(dir: &TempDir, excluded: &str) -> TestResult {
        let staged = get_staged_diff_content(dir)?;
        if staged.contains(excluded) {
            let message =
                format!("expected staged diff not to contain '{excluded}'\n\nactual:\n{staged}");
            let error = message.into();
            return Err(error);
        }
        Ok(())
    }

    fn assert_nothing_staged(dir: &TempDir) -> TestResult {
        let staged = get_staged_diff_content(dir)?;
        if !staged.is_empty() {
            let message = format!("expected nothing staged\n\nactual:\n{staged}");
            let error = message.into();
            return Err(error);
        }
        Ok(())
    }

    #[test]
    fn version_flag() {
        let expected_stdout = format!(
            "git-add-lines \nversion: {}\nrevision: {}\nbuild-time: {}\n",
            env!("CARGO_PKG_VERSION"),
            env!("REVISION"),
            env!("BUILD_TIME"),
        );
        cargo_bin_cmd!("git-add-lines")
            .arg("--version")
            .assert()
            .success()
            .stdout(expected_stdout);
    }

    #[test]
    fn help_flag() {
        let expected_stdout_1 =
            predicate::str::contains("Stage specific lines from a file by diff line number");
        cargo_bin_cmd!("git-add-lines")
            .arg("--help")
            .assert()
            .success()
            .stdout(expected_stdout_1);
    }

    #[test]
    fn no_arguments_shows_error() {
        let expected_stderr_1 = predicate::str::contains("required");
        cargo_bin_cmd!("git-add-lines")
            .assert()
            .failure()
            .stderr(expected_stderr_1);
    }

    #[test]
    fn no_lines_shows_numbered_diff() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\n")?;
        modify_file(&dir, "test.txt", "line 1\nline 2 modified\n")?;

        let expected_stdout_1 = predicate::str::contains("2  -line 2");
        let expected_stdout_2 = predicate::str::contains("3  +line 2 modified");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .arg("test.txt")
            .assert()
            .success()
            .stdout(expected_stdout_1)
            .stdout(expected_stdout_2);

        Ok(())
    }

    #[test]
    fn no_unstaged_changes_shows_error() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\n")?;

        let expected_stderr_1 = predicate::str::contains("No unstaged changes");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1"])
            .assert()
            .failure()
            .stderr(expected_stderr_1);

        Ok(())
    }

    #[test]
    fn context_line_shows_error() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\nline 3\n")?;
        modify_file(&dir, "test.txt", "line 1\nline 2 modified\nline 3\n")?;

        let expected_stderr_1 =
            predicate::str::contains("Line 1 is not a changed line in the diff");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1"])
            .assert()
            .failure()
            .stderr(expected_stderr_1);

        Ok(())
    }

    #[test]
    fn stage_single_line() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\nline 3\n")?;
        modify_file(&dir, "test.txt", "line 1\nline 2 modified\nline 3\n")?;

        let expected_stdout_1 = predicate::str::contains("Staged 2 line(s)");
        let expected_stdout_2 = predicate::str::contains("-2: line 2");
        let expected_stdout_3 = predicate::str::contains("+3: line 2 modified");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "2", "3"])
            .assert()
            .success()
            .stdout(expected_stdout_1)
            .stdout(expected_stdout_2)
            .stdout(expected_stdout_3);

        assert_staged_contains(&dir, "-line 2")?;
        assert_staged_contains(&dir, "+line 2 modified")?;

        Ok(())
    }

    #[test]
    fn stage_multiple_lines_separate_hunks() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(
            &dir,
            "test.txt",
            "line 1\nline 2\nline 3\nline 4\nline 5\nline 6\nline 7\nline 8\nline 9\nline 10\n",
        )?;
        modify_file(
            &dir,
            "test.txt",
            "line 1 modified\nline 2\nline 3\nline 4\nline 5\nline 6\nline 7\nline 8\nline 9 modified\nline 10\n",
        )?;

        let expected_stdout_1 = predicate::str::contains("Staged 4 line(s)");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1", "2", "9", "10"])
            .assert()
            .success()
            .stdout(expected_stdout_1);

        assert_staged_contains(&dir, "-line 1")?;
        assert_staged_contains(&dir, "+line 1 modified")?;
        assert_staged_contains(&dir, "-line 9")?;
        assert_staged_contains(&dir, "+line 9 modified")?;

        Ok(())
    }

    #[test]
    fn stage_multiple_lines_same_hunk() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\nline 3\n")?;
        modify_file(
            &dir,
            "test.txt",
            "line 1 modified\nline 2 modified\nline 3\n",
        )?;

        let expected_stdout_1 = predicate::str::contains("Staged 4 line(s)");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1", "2", "3", "4"])
            .assert()
            .success()
            .stdout(expected_stdout_1);

        assert_staged_contains(&dir, "-line 1")?;
        assert_staged_contains(&dir, "-line 2")?;
        assert_staged_contains(&dir, "+line 1 modified")?;
        assert_staged_contains(&dir, "+line 2 modified")?;

        Ok(())
    }

    #[test]
    fn stage_added_lines() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\n")?;
        modify_file(&dir, "test.txt", "line 1\nnew line\nline 2\n")?;

        let expected_stdout_1 = predicate::str::contains("Staged 1 line(s)");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "2"])
            .assert()
            .success()
            .stdout(expected_stdout_1);

        assert_staged_contains(&dir, "+new line")?;

        Ok(())
    }

    #[test]
    fn file_not_in_repo_shows_error() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();

        let expected_stderr_1 = predicate::str::contains("File not found: nonexistent.txt");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["nonexistent.txt", "1"])
            .assert()
            .failure()
            .stderr(expected_stderr_1);

        Ok(())
    }

    #[test]
    fn stage_deleted_line_shows_in_output() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\nline 3\n")?;
        modify_file(&dir, "test.txt", "line 1\nline 3\n")?;

        let expected_stdout_1 = predicate::str::contains("line 2");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "2"])
            .assert()
            .success()
            .stdout(expected_stdout_1);

        assert_staged_contains(&dir, "-line 2")?;

        Ok(())
    }

    #[test]
    fn stage_new_untracked_file() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "existing.txt", "placeholder\n")?;
        let new_file = dir.path().join("new.txt");
        fs::write(&new_file, "line 1\nline 2\nline 3\n")?;

        let expected_stderr_1 = predicate::str::contains("No unstaged changes");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["new.txt", "1", "2"])
            .assert()
            .failure()
            .stderr(expected_stderr_1);

        Ok(())
    }

    #[test]
    fn stage_partial_hunk() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\nline 3\nline 4\n")?;
        modify_file(
            &dir,
            "test.txt",
            "line 1 modified\nline 2 modified\nline 3 modified\nline 4\n",
        )?;

        let expected_stdout_1 = predicate::str::contains("Staged 2 line(s)");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "2", "5"])
            .assert()
            .success()
            .stdout(expected_stdout_1);

        assert_staged_contains(&dir, "-line 2")?;
        assert_staged_contains(&dir, "+line 2 modified")?;

        let staged = get_staged_diff_content(&dir)?;
        if staged.contains("line 1 modified") {
            let error = "line 1 should not be staged".into();
            return Err(error);
        }
        if staged.contains("line 3 modified") {
            let error = "line 3 should not be staged".into();
            return Err(error);
        }

        Ok(())
    }

    #[test]
    fn stage_from_subdirectory() -> TestResult {
        let dir = setup_git_repo()?;
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\n")?;
        modify_file(&dir, "test.txt", "line 1\nline 2 modified\n")?;

        let subdir = dir.path().join("subdir");
        fs::create_dir_all(&subdir)?;

        let expected_stdout_1 = predicate::str::contains("Staged 2 line(s)");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(&subdir)
            .args(["../test.txt", "2", "3"])
            .assert()
            .success()
            .stdout(expected_stdout_1);

        assert_staged_contains(&dir, "+line 2 modified")?;

        Ok(())
    }

    #[test]
    fn stage_file_with_spaces_in_path() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "file with spaces.txt", "line 1\nline 2\n")?;
        modify_file(&dir, "file with spaces.txt", "line 1\nline 2 modified\n")?;

        let expected_stdout_1 = predicate::str::contains("Staged 2 line(s)");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["file with spaces.txt", "2", "3"])
            .assert()
            .success()
            .stdout(expected_stdout_1);

        assert_staged_contains(&dir, "+line 2 modified")?;

        Ok(())
    }

    #[test]
    fn stage_file_without_trailing_newline() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2")?;
        modify_file(&dir, "test.txt", "line 1\nline 2 modified")?;

        let expected_stdout_1 = predicate::str::contains("Staged");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "2", "4"])
            .assert()
            .success()
            .stdout(expected_stdout_1);

        assert_staged_contains(&dir, "+line 2 modified")?;

        Ok(())
    }

    #[test]
    fn stage_first_line_of_file() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\nline 3\n")?;
        modify_file(&dir, "test.txt", "line 1 modified\nline 2\nline 3\n")?;

        let expected_stdout_1 = predicate::str::contains("-1: line 1");
        let expected_stdout_2 = predicate::str::contains("+2: line 1 modified");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1", "2"])
            .assert()
            .success()
            .stdout(expected_stdout_1)
            .stdout(expected_stdout_2);

        assert_staged_contains(&dir, "-line 1")?;
        assert_staged_contains(&dir, "+line 1 modified")?;

        Ok(())
    }

    #[test]
    fn stage_last_line_of_file() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\nline 3\n")?;
        modify_file(&dir, "test.txt", "line 1\nline 2\nline 3 modified\n")?;

        let expected_stdout_1 = predicate::str::contains("-3: line 3");
        let expected_stdout_2 = predicate::str::contains("+4: line 3 modified");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "3", "4"])
            .assert()
            .success()
            .stdout(expected_stdout_1)
            .stdout(expected_stdout_2);

        assert_staged_contains(&dir, "-line 3")?;
        assert_staged_contains(&dir, "+line 3 modified")?;

        Ok(())
    }

    #[test]
    fn stage_empty_line_addition() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\n")?;
        modify_file(&dir, "test.txt", "line 1\n\nline 2\n")?;

        let expected_stdout_1 = predicate::str::contains("Staged 1 line(s)");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "2"])
            .assert()
            .success()
            .stdout(expected_stdout_1);

        assert_staged_contains(&dir, "+\n")?;

        Ok(())
    }

    #[test]
    fn stage_with_duplicate_line_numbers() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\nline 3\n")?;
        modify_file(&dir, "test.txt", "line 1\nline 2 modified\nline 3\n")?;

        let expected_stdout_1 = predicate::str::contains("Staged 2 line(s)");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "2", "3", "2", "3"])
            .assert()
            .success()
            .stdout(expected_stdout_1);

        assert_staged_contains(&dir, "-line 2")?;
        assert_staged_contains(&dir, "+line 2 modified")?;

        Ok(())
    }

    #[test]
    fn stage_line_with_special_characters() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "normal line\n")?;
        modify_file(
            &dir,
            "test.txt",
            "special: $HOME `cmd` \"quotes\" 'single'\n",
        )?;

        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1", "2"])
            .assert()
            .success();

        assert_staged_contains(&dir, "+special: $HOME `cmd` \"quotes\" 'single'")?;

        Ok(())
    }

    #[test]
    fn stage_very_long_line() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        let long_line = "x".repeat(10000);
        create_and_commit_file(&dir, "test.txt", "short\n")?;
        let modified_content = format!("{long_line}\n");
        modify_file(&dir, "test.txt", &modified_content)?;

        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1", "2"])
            .assert()
            .success();

        let staged_addition = format!("+{long_line}");
        assert_staged_contains(&dir, &staged_addition)?;

        Ok(())
    }

    #[test]
    fn stage_line_at_hunk_boundary() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(
            &dir,
            "test.txt",
            "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n",
        )?;
        modify_file(
            &dir,
            "test.txt",
            "1 modified\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n",
        )?;

        let expected_stdout_1 = predicate::str::contains("Staged 2 line(s)");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1", "2"])
            .assert()
            .success()
            .stdout(expected_stdout_1);

        assert_staged_contains(&dir, "-1")?;
        assert_staged_contains(&dir, "+1 modified")?;

        Ok(())
    }

    #[test]
    fn stage_only_addition_not_deletion() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\n")?;
        modify_file(&dir, "test.txt", "line 1\nnew line\nline 2\n")?;

        let expected_stdout_1 = predicate::str::contains("Staged 1 line(s)");
        let expected_stdout_2 = predicate::str::contains("+2: new line");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "2"])
            .assert()
            .success()
            .stdout(expected_stdout_1)
            .stdout(expected_stdout_2);

        assert_staged_contains(&dir, "+new line")?;

        Ok(())
    }

    #[test]
    fn stage_deletion_without_addition() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\nline 3\n")?;
        modify_file(&dir, "test.txt", "line 1\nline 2 modified\nline 3\n")?;

        let expected_stdout_1 = predicate::str::contains("Staged 1 line(s)");
        let expected_stdout_2 = predicate::str::contains("-2: line 2");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "2"])
            .assert()
            .success()
            .stdout(expected_stdout_1)
            .stdout(expected_stdout_2);

        assert_staged_contains(&dir, "-line 2")?;

        let staged = get_staged_diff_content(&dir)?;
        if staged.contains("+line 2 modified") {
            let error = "addition should not be staged".into();
            return Err(error);
        }

        Ok(())
    }

    #[test]
    fn stage_only_deletion_not_addition() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nto delete\nline 3\n")?;
        modify_file(&dir, "test.txt", "line 1\nline 3\n")?;

        let expected_stdout_1 = predicate::str::contains("Staged 1 line(s)");
        let expected_stdout_2 = predicate::str::contains("-2: to delete");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "2"])
            .assert()
            .success()
            .stdout(expected_stdout_1)
            .stdout(expected_stdout_2);

        assert_staged_contains(&dir, "-to delete")?;

        Ok(())
    }

    #[test]
    fn stage_lines_out_of_order() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\nline 3\n")?;
        modify_file(
            &dir,
            "test.txt",
            "line 1 modified\nline 2 modified\nline 3 modified\n",
        )?;

        let expected_stdout_1 = predicate::str::contains("Staged 4 line(s)");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "6", "3", "4", "1"])
            .assert()
            .success()
            .stdout(expected_stdout_1);

        assert_staged_contains(&dir, "-line 1")?;
        assert_staged_contains(&dir, "+line 1 modified")?;
        assert_staged_contains(&dir, "-line 3")?;
        assert_staged_contains(&dir, "+line 3 modified")?;

        let staged = get_staged_diff_content(&dir)?;
        if staged.contains("line 2 modified") {
            let error = "line 2 should not be staged".into();
            return Err(error);
        }

        Ok(())
    }

    #[test]
    fn single_line_file_modification() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "only line\n")?;
        modify_file(&dir, "test.txt", "only line modified\n")?;

        let expected_stdout_1 = predicate::str::contains("Staged 2 line(s)");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1", "2"])
            .assert()
            .success()
            .stdout(expected_stdout_1);

        assert_staged_contains(&dir, "-only line")?;
        assert_staged_contains(&dir, "+only line modified")?;

        Ok(())
    }

    #[test]
    fn stage_whitespace_only_change() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "no trailing space\n")?;
        modify_file(&dir, "test.txt", "no trailing space   \n")?;

        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1", "2"])
            .assert()
            .success();

        assert_staged_contains(&dir, "+no trailing space   ")?;

        Ok(())
    }

    #[test]
    fn stage_tab_characters() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "no tabs\n")?;
        modify_file(&dir, "test.txt", "\ttabbed\tline\t\n")?;

        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1", "2"])
            .assert()
            .success();

        assert_staged_contains(&dir, "+\ttabbed\tline\t")?;

        Ok(())
    }

    #[test]
    fn outside_git_repo_shows_error() -> TestResult {
        let dir = TempDir::new()?;
        let repo_path = dir.path();
        let file_path = dir.path().join("test.txt");
        fs::write(&file_path, "line 1\n")?;

        let not_a_repository = predicate::str::contains("not a git repository");
        let fatal = predicate::str::contains("fatal");
        let repository_error = not_a_repository.or(fatal);
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1"])
            .assert()
            .failure()
            .stderr(repository_error);

        Ok(())
    }

    #[test]
    fn binary_file_shows_error() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        let binary_content: Vec<u8> = vec![0x00, 0x01, 0x02, 0xFF, 0xFE, 0x89, 0x50, 0x4E, 0x47];
        let file_path = dir.path().join("binary.bin");
        fs::write(&file_path, &binary_content)?;
        run_git(&dir, &["add", "binary.bin"])?;
        run_git(&dir, &["commit", "--message", "add binary"])?;

        let modified_binary: Vec<u8> =
            vec![0x00, 0x01, 0x02, 0xFF, 0xFE, 0x89, 0x50, 0x4E, 0x47, 0x0D];
        fs::write(&file_path, &modified_binary)?;

        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["binary.bin", "1"])
            .assert()
            .failure();

        Ok(())
    }

    #[test]
    fn utf8_unicode_content() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "hello world\n")?;
        modify_file(
            &dir,
            "test.txt",
            "h\u{e9}llo w\u{f6}rld \u{65e5}\u{672c}\u{8a9e} emoji: \u{1f389}\n",
        )?;

        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1", "2"])
            .assert()
            .success();

        assert_staged_contains(
            &dir,
            "+h\u{e9}llo w\u{f6}rld \u{65e5}\u{672c}\u{8a9e} emoji: \u{1f389}",
        )?;

        Ok(())
    }

    #[test]
    fn line_number_zero_shows_error() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\n")?;
        modify_file(&dir, "test.txt", "line 1 modified\nline 2\n")?;

        let expected_stderr_1 = predicate::str::contains("Line 0 is outside diff range");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "0"])
            .assert()
            .failure()
            .stderr(expected_stderr_1);

        Ok(())
    }

    #[test]
    fn already_partially_staged_file() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\nline 3\nline 4\n")?;
        modify_file(
            &dir,
            "test.txt",
            "line 1 modified\nline 2 modified\nline 3 modified\nline 4\n",
        )?;

        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1", "4"])
            .assert()
            .success();

        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "2", "4"])
            .assert()
            .success();

        let staged = get_staged_diff_content(&dir)?;
        if !staged.contains("+line 1 modified") {
            let error = "line 1 should be staged".into();
            return Err(error);
        }
        if !staged.contains("+line 2 modified") {
            let error = "line 2 should be staged".into();
            return Err(error);
        }
        if staged.contains("line 3 modified") {
            let error = "line 3 should not be staged".into();
            return Err(error);
        }

        Ok(())
    }

    #[test]
    fn renamed_file_with_modifications() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "old_name.txt", "line 1\nline 2\n")?;

        run_git(&dir, &["mv", "old_name.txt", "new_name.txt"])?;
        modify_file(&dir, "new_name.txt", "line 1 modified\nline 2\n")?;

        let expected_stdout_1 = predicate::str::contains("-1: line 1");
        let expected_stdout_2 = predicate::str::contains("+2: line 1 modified");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["new_name.txt", "1", "2"])
            .assert()
            .success()
            .stdout(expected_stdout_1)
            .stdout(expected_stdout_2);

        assert_staged_contains(&dir, "-line 1")?;
        assert_staged_contains(&dir, "+line 1 modified")?;

        Ok(())
    }

    #[test]
    fn file_gains_trailing_newline() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1")?;
        modify_file(&dir, "test.txt", "line 1\n")?;

        let expected_stdout_1 = predicate::str::contains("Staged 2 line(s)");
        let expected_stdout_2 = predicate::str::contains("-1: line 1");
        let expected_stdout_3 = predicate::str::contains("+3: line 1");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1", "3"])
            .assert()
            .success()
            .stdout(expected_stdout_1)
            .stdout(expected_stdout_2)
            .stdout(expected_stdout_3);

        assert_staged_contains(&dir, "-line 1")?;
        assert_staged_contains(&dir, "+line 1")?;

        Ok(())
    }

    #[test]
    fn file_loses_trailing_newline() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\n")?;
        modify_file(&dir, "test.txt", "line 1")?;

        let expected_stdout_1 = predicate::str::contains("Staged 2 line(s)");
        let expected_stdout_2 = predicate::str::contains("-1: line 1");
        let expected_stdout_3 = predicate::str::contains("+2: line 1");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1", "2"])
            .assert()
            .success()
            .stdout(expected_stdout_1)
            .stdout(expected_stdout_2)
            .stdout(expected_stdout_3);

        assert_staged_contains(&dir, "-line 1")?;
        assert_staged_contains(&dir, "+line 1")?;

        Ok(())
    }

    #[test]
    fn deleted_file_all_lines() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\n")?;
        let file_path = dir.path().join("test.txt");
        fs::remove_file(&file_path)?;

        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1", "2"])
            .assert()
            .success();

        assert_staged_contains(&dir, "-line 1")?;
        assert_staged_contains(&dir, "-line 2")?;

        Ok(())
    }

    #[test]
    fn deleted_file_partial_fails() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\n")?;
        let file_path = dir.path().join("test.txt");
        fs::remove_file(&file_path)?;

        let expected_stderr_1 = predicate::str::contains("git apply failed");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1"])
            .assert()
            .failure()
            .stderr(expected_stderr_1);

        Ok(())
    }

    #[test]
    fn file_in_deeply_nested_directory() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        let nested_dir = dir.path().join("a/b/c/d/e");
        fs::create_dir_all(&nested_dir)?;

        let file_path = nested_dir.join("test.txt");
        fs::write(&file_path, "line 1\nline 2\n")?;
        run_git(&dir, &["add", "a/b/c/d/e/test.txt"])?;
        run_git(&dir, &["commit", "--message", "add nested file"])?;

        fs::write(&file_path, "line 1 modified\nline 2\n")?;

        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["a/b/c/d/e/test.txt", "1", "2"])
            .assert()
            .success();

        assert_staged_contains(&dir, "+line 1 modified")?;

        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_file_no_unstaged_changes() -> TestResult {
        use std::os::unix::fs::symlink;

        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "real.txt", "line 1\nline 2\n")?;

        let link_path = dir.path().join("link.txt");
        let real_path = dir.path().join("real.txt");
        symlink(&real_path, &link_path)?;

        modify_file(&dir, "real.txt", "line 1 modified\nline 2\n")?;

        let expected_stderr_1 = predicate::str::contains("No unstaged changes");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["link.txt", "1"])
            .assert()
            .failure()
            .stderr(expected_stderr_1);

        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_file_use_real_path() -> TestResult {
        use std::os::unix::fs::symlink;

        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "real.txt", "line 1\nline 2\n")?;

        let link_path = dir.path().join("link.txt");
        let real_path = dir.path().join("real.txt");
        symlink(&real_path, &link_path)?;

        modify_file(&dir, "real.txt", "line 1 modified\nline 2\n")?;

        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["real.txt", "1", "2"])
            .assert()
            .success();

        assert_staged_contains(&dir, "+line 1 modified")?;

        Ok(())
    }

    #[test]
    fn empty_file_becomes_non_empty() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "")?;
        modify_file(&dir, "test.txt", "new content\n")?;

        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1"])
            .assert()
            .success();

        assert_staged_contains(&dir, "+new content")?;

        Ok(())
    }

    #[test]
    fn non_empty_file_becomes_empty() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "content\n")?;
        modify_file(&dir, "test.txt", "")?;

        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1"])
            .assert()
            .success();

        assert_staged_contains(&dir, "-content")?;

        Ok(())
    }

    #[test]
    fn crlf_line_endings() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();

        run_git(&dir, &["config", "core.autocrlf", "false"])?;

        let file_path = dir.path().join("test.txt");
        fs::write(&file_path, "line 1\r\nline 2\r\n")?;
        run_git(&dir, &["add", "test.txt"])?;
        run_git(&dir, &["commit", "--message", "add crlf file"])?;

        fs::write(&file_path, "line 1 modified\r\nline 2\r\n")?;

        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1", "2"])
            .assert()
            .success();

        assert_staged_contains(&dir, "+line 1 modified")?;

        Ok(())
    }

    #[test]
    fn very_large_line_number() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\n")?;
        modify_file(&dir, "test.txt", "line 1 modified\nline 2\n")?;

        let expected_stderr_1 = predicate::str::contains("Line 999999 is outside diff range");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "999999"])
            .assert()
            .failure()
            .stderr(expected_stderr_1);

        Ok(())
    }

    #[test]
    fn stage_inclusive_range() -> TestResult {
        let dir = setup_git_repo()?;
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\nline 3\n")?;
        modify_file(&dir, "test.txt", "line 1\nline 2 modified\nline 3\n")?;

        let repo_path = dir.path();
        let expected_stdout = predicate::str::contains("Staged 2 line(s)");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "2-3"])
            .assert()
            .success()
            .stdout(expected_stdout);

        assert_staged_contains(&dir, "-line 2")?;
        assert_staged_contains(&dir, "+line 2 modified")?;
        Ok(())
    }

    #[test]
    fn stage_mixed_overlapping_ranges_skips_context() -> TestResult {
        let dir = setup_git_repo()?;
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\nline 3\n")?;
        modify_file(&dir, "test.txt", "line 1\nline 2 modified\nline 3\n")?;

        let repo_path = dir.path();
        let expected_stdout = predicate::str::contains("Staged 2 line(s)");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1-2", "2-4", "3"])
            .assert()
            .success()
            .stdout(expected_stdout);

        assert_staged_contains(&dir, "-line 2")?;
        assert_staged_contains(&dir, "+line 2 modified")?;
        Ok(())
    }

    #[test]
    fn stage_range_across_hunks() -> TestResult {
        let dir = setup_git_repo()?;
        create_and_commit_file(
            &dir,
            "test.txt",
            "line 1\nline 2\nline 3\nline 4\nline 5\nline 6\nline 7\nline 8\nline 9\nline 10\n",
        )?;
        modify_file(
            &dir,
            "test.txt",
            "line 1 modified\nline 2\nline 3\nline 4\nline 5\nline 6\nline 7\nline 8\nline 9 modified\nline 10\n",
        )?;

        let repo_path = dir.path();
        let expected_stdout = predicate::str::contains("Staged 4 line(s)");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1-10"])
            .assert()
            .success()
            .stdout(expected_stdout);

        assert_staged_contains(&dir, "-line 1")?;
        assert_staged_contains(&dir, "+line 1 modified")?;
        assert_staged_contains(&dir, "-line 9")?;
        assert_staged_contains(&dir, "+line 9 modified")?;
        Ok(())
    }

    #[test]
    fn stage_partial_range_leaves_other_changes_unstaged() -> TestResult {
        let dir = setup_git_repo()?;
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\nline 3\n")?;
        modify_file(
            &dir,
            "test.txt",
            "line 1 modified\nline 2 modified\nline 3 modified\n",
        )?;

        let repo_path = dir.path();
        let expected_stdout = predicate::str::contains("Staged 2 line(s)");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "4-5"])
            .assert()
            .success()
            .stdout(expected_stdout);

        assert_staged_contains(&dir, "+line 1 modified")?;
        assert_staged_contains(&dir, "+line 2 modified")?;
        assert_staged_excludes(&dir, "line 3 modified")?;
        assert_staged_excludes(&dir, "-line 1")?;
        Ok(())
    }

    #[test]
    fn invalid_selection_does_not_stage_valid_lines() -> TestResult {
        let dir = setup_git_repo()?;
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\nline 3\n")?;
        modify_file(&dir, "test.txt", "line 1\nline 2 modified\nline 3\n")?;

        for (selection, message) in [
            ("1", "Line 1 is not a changed line"),
            ("0", "Line 0 is outside diff range"),
            ("999999", "Line 999999 is outside diff range"),
            ("1-999999999", "Line 999999999 is outside diff range"),
            ("0-3", "Line 0 is outside diff range"),
            ("3-2", "Range 3-2 is reversed"),
            ("2-", "Invalid selection"),
            ("2-3-4", "Invalid selection"),
        ] {
            let repo_path = dir.path();
            let expected_stderr = predicate::str::contains(message);
            cargo_bin_cmd!("git-add-lines")
                .current_dir(repo_path)
                .args(["test.txt", "2", selection])
                .assert()
                .failure()
                .stderr(expected_stderr);
        }

        assert_nothing_staged(&dir)?;
        Ok(())
    }

    #[test]
    fn context_only_range_shows_error() -> TestResult {
        let dir = setup_git_repo()?;
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\nline 3\n")?;
        modify_file(&dir, "test.txt", "line 1\nline 2 modified\nline 3\n")?;

        let repo_path = dir.path();
        let expected_stderr = predicate::str::contains("No matching lines");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1-1"])
            .assert()
            .failure()
            .stderr(expected_stderr);

        assert_nothing_staged(&dir)?;
        Ok(())
    }

    #[test]
    fn range_skips_newline_markers() -> TestResult {
        let dir = setup_git_repo()?;
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2")?;
        modify_file(&dir, "test.txt", "line 1\nline 2 modified")?;

        let repo_path = dir.path();
        let expected_stdout = predicate::str::contains("Staged 2 line(s)");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["test.txt", "1-5"])
            .assert()
            .success()
            .stdout(expected_stdout);

        assert_staged_contains(&dir, "-line 2")?;
        assert_staged_contains(&dir, "+line 2 modified")?;
        Ok(())
    }

    #[test]
    fn dry_run_range_shows_patch_without_staging() -> TestResult {
        let dir = setup_git_repo()?;
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\n")?;
        modify_file(&dir, "test.txt", "line 1 modified\nline 2\n")?;

        let repo_path = dir.path();
        let expected_stdout_1 = predicate::str::contains("-line 1");
        let expected_stdout_2 = predicate::str::contains("+line 1 modified");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["--dry-run", "test.txt", "1-3"])
            .assert()
            .success()
            .stdout(expected_stdout_1)
            .stdout(expected_stdout_2);

        assert_nothing_staged(&dir)?;
        Ok(())
    }

    #[test]
    fn dry_run_shows_patch_without_staging() -> TestResult {
        let dir = setup_git_repo()?;
        let repo_path = dir.path();
        create_and_commit_file(&dir, "test.txt", "line 1\nline 2\n")?;
        modify_file(&dir, "test.txt", "line 1 modified\nline 2\n")?;

        let expected_stdout_1 = predicate::str::contains("-line 1");
        let expected_stdout_2 = predicate::str::contains("+line 1 modified");
        cargo_bin_cmd!("git-add-lines")
            .current_dir(repo_path)
            .args(["--dry-run", "test.txt", "1", "2"])
            .assert()
            .success()
            .stdout(expected_stdout_1)
            .stdout(expected_stdout_2);

        let staged = get_staged_diff_content(&dir)?;
        if !staged.is_empty() {
            let error = "nothing should be staged after dry-run".into();
            return Err(error);
        }

        Ok(())
    }
}
