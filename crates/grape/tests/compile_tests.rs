//! End-to-end compile tests: each test drives the real `grape` binary
//! (including its clap CLI parsing) through `init`/`build`/`run` in an
//! isolated temporary project, with the freshly built `gobol` compiler on
//! the child `PATH`.

mod common;

use common::{assert_success, cleanup, init_project, run_grape, stdout_of};
use std::fs;
use std::path::PathBuf;

#[test]
fn init_creates_project_scaffold() {
    let dir = init_project("init");
    cleanup(&dir);
}

#[test]
fn run_imports_a_local_path_dependency_from_src() {
    let dir = init_project("path_dependency");
    let dependency = dir.join("local-http");
    fs::create_dir_all(dependency.join("src")).expect("create local dependency source dir");
    fs::write(
        dependency.join("grape.toml"),
        "[project]\nname = \"local-http\"\nversion = \"0.1.0\"\n",
    )
    .expect("write local dependency manifest");
    fs::write(
        dependency.join("src").join("http.gbl"),
        "func answer(): int {\n    return 42;\n}\n",
    )
    .expect("write local dependency module");
    fs::write(
        dir.join("grape.toml"),
        "[project]\nname = \"path_dependency\"\nversion = \"0.1.0\"\nentry = \"src/main.gbl\"\n\n[dependencies]\nhttp = { path = \"local-http\" }\n",
    )
    .expect("write path dependency to app manifest");
    fs::write(
        dir.join("src").join("main.gbl"),
        "import http;\n\nfunc main() {\n    io::println(http::answer());\n}\n",
    )
    .expect("write app entry that imports the local module");

    let output = run_grape(&dir, &["run"]);
    assert_success(&output, "grape run with a local path dependency");
    assert!(
        stdout_of(&output).contains("42"),
        "the app should call the local dependency: {}",
        stdout_of(&output)
    );
    cleanup(&dir);
}

#[test]
fn version_flag_prints_the_binding_version() {
    let dir = init_project("version");
    let output = run_grape(&dir, &["--version"]);
    assert_success(&output, "grape --version");
    assert!(
        stdout_of(&output).contains("Grape version: 0.2.0"),
        "unexpected --version output: {}",
        stdout_of(&output)
    );
    cleanup(&dir);
}

#[test]
fn build_produces_a_binary_in_the_debug_profile() {
    let dir = init_project("build");
    // Default output name → target/<triple>/<profile>/<project>.exe; a
    // custom `-o` name lands in the project dir instead, so the profile
    // directory assertion below only holds for the default.
    let output = run_grape(&dir, &["build"]);
    assert_success(&output, "grape build");
    let stdout = stdout_of(&output);
    assert!(
        stdout.contains("Finished"),
        "build output should mention the artifact: {stdout}"
    );
    // Debug is the default profile: the artifact lands in the debug dir.
    assert!(
        stdout.contains("debug"),
        "default build should target the debug profile: {stdout}"
    );
    assert!(
        dir.join("target").exists(),
        "build should create the target dir"
    );
    cleanup(&dir);
}

#[test]
fn release_and_debug_flags_are_last_wins() {
    let dir = init_project("last_wins");

    // `--release --debug`: the later flag wins → debug profile.
    let output = run_grape(&dir, &["build", "--release", "--debug"]);
    assert_success(&output, "grape build --release --debug");
    let stdout = stdout_of(&output);
    assert!(
        stdout.contains("debug"),
        "--debug given last should select the debug profile: {stdout}"
    );

    // `--debug --release`: the later flag wins → release profile.
    let output = run_grape(&dir, &["build", "--debug", "--release"]);
    assert_success(&output, "grape build --debug --release");
    let stdout = stdout_of(&output);
    assert!(
        stdout.contains("release"),
        "--release given last should select the release profile: {stdout}"
    );

    cleanup(&dir);
}

#[test]
fn run_builds_and_executes_the_program() {
    let dir = init_project("run");
    let output = run_grape(&dir, &["run"]);
    assert_success(&output, "grape run");
    assert!(
        stdout_of(&output).contains("Hello, World!"),
        "the compiled program should run: {}",
        stdout_of(&output)
    );
    cleanup(&dir);
}

#[test]
fn run_forwards_program_args_after_the_separator() {
    let dir: PathBuf = init_project("run_args");
    fs::write(
        dir.join("src").join("main.gbl"),
        "import std::args;\n\nfunc main() {\n    io::println(args::argv(1));\n}\n",
    )
    .expect("write args-aware src/main.gbl");

    let output = run_grape(&dir, &["run", "--", "hello", "world"]);
    assert_success(&output, "grape run -- hello world");
    assert!(
        stdout_of(&output).contains("hello"),
        "program args after `--` should reach the program: {}",
        stdout_of(&output)
    );
    cleanup(&dir);
}
