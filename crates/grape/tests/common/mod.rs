//! Test harness for grape's compile/run e2e tests.
//!
//! `grape` spawns the `gobol` compiler by name from `PATH`, so the harness
//! makes sure the freshly built `gobol` binary exists and prepends its
//! directory to the child `PATH` (without mutating the test process's own
//! environment).

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Once;

static INIT: Once = Once::new();

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

/// Build the `gobol` compiler binary (dev profile) exactly once per test run.
fn init_test_env() {
    INIT.call_once(|| {
        let status = Command::new("cargo")
            .args(["build", "--bin", "gobol"])
            .current_dir(workspace_root())
            .status()
            .expect("failed to run cargo build for the gobol compiler");
        assert!(status.success(), "gobol compiler build failed");
    });
}

fn grape_binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_grape"))
}

fn gobol_binary_dir() -> PathBuf {
    workspace_root().join("target").join("debug")
}

/// Run `grape <args>` inside `project_dir` with the freshly built `gobol`
/// compiler prepended to the child `PATH`. `GOBOL_RUNTIME` pins the linked
/// C runtime to the workspace copy so the tests stay hermetic even when an
/// older gobol installation exists on the machine.
pub fn run_grape(project_dir: &Path, args: &[&str]) -> Output {
    init_test_env();
    let path_var = env::join_paths(
        std::iter::once(gobol_binary_dir())
            .chain(env::split_paths(&env::var_os("PATH").unwrap_or_default())),
    )
    .expect("failed to assemble PATH for the grape subprocess");
    let workspace_runtime = workspace_root().join("std").join("runtime.c");
    Command::new(grape_binary())
        .args(args)
        .current_dir(project_dir)
        .env("PATH", path_var)
        .env("GOBOL_RUNTIME", &workspace_runtime)
        .output()
        .expect("failed to spawn the grape binary")
}

pub fn stdout_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

pub fn assert_success(output: &Output, context: &str) {
    assert!(
        output.status.success(),
        "{context} failed ({}):\n--- stdout ---\n{}\n--- stderr ---\n{}",
        output.status,
        stdout_of(output),
        stderr_of(output)
    );
}

/// Create an isolated temporary project via `grape init` and return its dir.
pub fn init_project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("grape_compile_test_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test project dir");

    let output = run_grape(&dir, &["init"]);
    assert_success(&output, "grape init");
    assert!(
        dir.join("grape.toml").exists(),
        "grape init should write grape.toml"
    );
    assert!(
        dir.join("src").join("main.gbl").exists(),
        "grape init should write the example src/main.gbl"
    );
    dir
}

pub fn cleanup(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}
