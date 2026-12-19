use clap::{CommandFactory, Parser, Subcommand};

use colored::*;

use git2::{Repository, ResetType};

use gobol_cli as gobol;

use serde::{Deserialize, Serialize};

use std::collections::{HashMap, HashSet};

use std::fs;

use std::io::{self, Write};

use std::path::{Path, PathBuf};

use std::process;

// ============ 常量 ============

const GRAPE_TOML: &str = "grape.toml";

const GRAPE_LOCK: &str = "grape.lock";

const GRAPE_ERR: &str = "grape.err";

const LIB_DIR: &str = "lib";

// ============ 错误处理 ============

#[derive(Debug)]
pub enum GrapeError {
    Io(io::Error),
    Toml(String),
    Git(git2::Error),
    NotFound(String),
    AlreadyExists(String),
    InvalidDependency(String),
    BadConfig(String),
    CommandFailed(String),
    NetworkError { dep: String, reason: String },
}

fn collect_dependency_manifests(config: &GrapeToml, project_root: &Path) -> Result<GrapeToml> {
    fn collect(
        config: &GrapeToml,
        project_root: &Path,
        visited: &mut HashSet<PathBuf>,
    ) -> Result<GrapeToml> {
        let mut effective = config.clone();
        for (name, spec) in &config.dependencies {
            validate_dependency(name, spec)?;
            let package_root = spec.package_root(project_root);
            if spec.path.is_some() {
                effective.dependencies.get_mut(name).unwrap().path =
                    Some(package_root.to_string_lossy().into_owned());
            }
            let manifest = package_root.join(GRAPE_TOML);
            if !manifest.exists() {
                continue;
            }
            let manifest_key = fs::canonicalize(&manifest).map_err(GrapeError::Io)?;
            if !visited.insert(manifest_key) {
                continue;
            }
            let nested = collect(&read_grape_toml_at(&manifest)?, &package_root, visited)?;
            effective = merge_grape_toml(&effective, &nested);
        }
        Ok(effective)
    }

    collect(config, project_root, &mut HashSet::new())
}

impl std::fmt::Display for GrapeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GrapeError::Io(e) => write!(f, "IO error: {}", e),
            GrapeError::Toml(e) => write!(f, "TOML error: {}", e),
            GrapeError::Git(e) => write!(f, "Git error: {}", e),
            GrapeError::NotFound(s) => write!(f, "Not found: {}", s),
            GrapeError::AlreadyExists(s) => write!(f, "Already exists: {}", s),
            GrapeError::InvalidDependency(s) => write!(f, "Invalid dependency: {}", s),
            GrapeError::BadConfig(s) => write!(f, "Bad configuration: {}", s),
            GrapeError::CommandFailed(s) => write!(f, "Command failed: {}", s),
            GrapeError::NetworkError { dep, reason } => {
                write!(f, "Network error for '{}': {}", dep, reason)
            }
        }
    }
}

impl std::error::Error for GrapeError {}

type Result<T> = std::result::Result<T, GrapeError>;

// ============ 数据结构 ============

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GrapeToml {
    pub project: Project,
    #[serde(default)]
    pub dependencies: HashMap<String, DependencySpec>,
    /// Optional `[build]` section: target triple, entry point, no_std,
    /// no_gc, link script, opt level. Absent for plain hosted apps.
    #[serde(default)]
    pub build: Option<gobol::config::BuildConfig>,
    /// Optional `[optimize]` section: per-profile Cranelift opt levels.
    #[serde(default)]
    pub optimize: Option<gobol::config::OptimizeConfig>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Project {
    pub name: String,
    pub version: String,
    /// Executable entry source. Library dependencies may omit this field.
    #[serde(default)]
    pub entry: Option<String>,
    pub authors: Option<Vec<String>>,
    pub description: Option<String>,
    pub license: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DependencySpec {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub repo: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tag: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub optional: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GrapeLock {
    pub version: u32,
    pub packages: HashMap<String, LockedPackage>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LockedPackage {
    pub repo: String,
    pub tag: String,
    pub commit: String,
}

// ============ 路径工具 ============

/// Base directory for cached packages and build artifacts.
///
/// Like Cargo, all compilation-local data lives under the single project
/// root directory `target/`:
///   * build artifacts (executables, intermediate `.o`/`.obj`) —
///     `target/{triple}/{debug|release}/`
///   * cached dependency packages — `target/grape/packages/<name>`
fn target_dir() -> PathBuf {
    PathBuf::from("target")
}

/// Base directory for cached packages: `target/grape/packages/`
fn packages_dir() -> PathBuf {
    target_dir().join("grape").join("packages")
}

/// Project library directory: `lib/`
fn lib_dir() -> PathBuf {
    PathBuf::from(LIB_DIR)
}

impl DependencySpec {
    fn git_url(&self) -> String {
        format!("https://github.com/{}.git", self.repo)
    }

    fn local_name(&self) -> String {
        self.repo
            .split('/')
            .next_back()
            .map(|s| s.to_string())
            .unwrap_or_else(|| self.repo.clone())
    }

    /// Cross-platform path to the cached package: `target/grape/packages/<name>`
    fn local_path(&self) -> PathBuf {
        packages_dir().join(self.local_name())
    }

    fn package_root(&self, project_root: &Path) -> PathBuf {
        match &self.path {
            Some(path) => {
                let path = PathBuf::from(path);
                if path.is_absolute() {
                    path
                } else {
                    project_root.join(path)
                }
            }
            None => self.local_path(),
        }
    }

    /// Cross-platform path to the materialised lib copy: `lib/<name>`
    fn lib_material_path(&self) -> PathBuf {
        lib_dir().join(self.local_name())
    }
}

fn validate_dependency(name: &str, spec: &DependencySpec) -> Result<()> {
    let valid = match spec.path.as_deref() {
        Some(path) => !path.trim().is_empty() && spec.repo.is_empty() && spec.tag.is_empty(),
        None => !spec.repo.trim().is_empty() && !spec.tag.trim().is_empty(),
    };
    if valid {
        Ok(())
    } else {
        Err(GrapeError::InvalidDependency(format!(
            "'{name}' must specify either path or both repo and tag"
        )))
    }
}

// ============ 错误日志 ============

/// Append a failed dependency to `grape.err`.
fn log_failed_dep(name: &str, reason: &str) {
    let entry = format!("[{}] {}: {}\n", chrono_or_now(), name, reason,);
    let _ = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(GRAPE_ERR)
        .and_then(|mut f| f.write_all(entry.as_bytes()));
}

fn chrono_or_now() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| format!("{}", d.as_secs()))
        .unwrap_or_else(|_| "0".to_string())
}

/// Print previously failed dependencies, then remove the error log.
fn report_failed_deps() {
    if !Path::new(GRAPE_ERR).exists() {
        return;
    }
    if let Ok(contents) = fs::read_to_string(GRAPE_ERR)
        && !contents.trim().is_empty()
    {
        eprintln!(
            "{}",
            "The following dependencies failed to resolve:".red().bold()
        );
        for line in contents.lines() {
            eprintln!("  {}", line.red());
        }
    }
    let _ = fs::remove_file(GRAPE_ERR);
}

// ============ 主函数 ============

/// Grape - Package Manager for Gobol.
#[derive(Parser)]
#[command(
    name = "grape",
    bin_name = "grape",
    about = "Grape - Package Manager for Gobol",
    after_help = "\
Examples:
  grape add gobol-org/math@0.1.0
  grape add gobol-org/test@0.2.0 --optional
  grape remove math
  grape update --latest
  grape build --release -o myapp"
)]

struct GrapeCli {
    /// Show the version (same as `grape version`)
    #[arg(long = "version", hide = true)]
    version_flag: bool,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Initialize a new Gobol project
    Init,
    /// Add a dependency (format: user/repo@tag)
    Add {
        /// Dependency specification(s): user/repo@tag
        #[arg(value_name = "user/repo@tag", required = true)]
        deps: Vec<String>,
        /// Add as optional dependency
        #[arg(long)]
        optional: bool,
    },
    /// Remove a dependency
    Remove {
        /// Dependency name(s) as declared in grape.toml
        #[arg(value_name = "name", required = true)]
        names: Vec<String>,
    },
    /// Update dependencies (use --latest for the newest tag)
    Update {
        /// Update only this dependency
        #[arg(value_name = "name")]
        name: Option<String>,
        /// Fetch the newest tag from the remote
        #[arg(long)]
        latest: bool,
    },
    /// List all dependencies
    List,
    /// Build and run the Gobol program
    Run(BuildArgs),
    /// Debug interactively; set source breakpoints with `-b <line,...>`.
    ///
    /// Debugger commands: c continue, s step, b/d <line>, q quit
    Debug(BuildArgs),
    /// Compile to native binary
    Build(BuildArgs),
    /// Clean build artifacts and cached packages
    Clean,
    /// Show the version
    Version,
}

/// Build options shared by `grape run`, `grape build` and `grape debug`,
/// BEFORE merging with the `[build]` section of grape.toml. Tokens after a
/// `--` separator are captured in `program_args` and handed to the target
/// program on run.
#[derive(Clone, Debug, clap::Args)]
struct BuildArgs {
    /// Enable verbose output
    #[arg(short = 'v', long)]
    verbose: bool,
    /// Skip grape.lock generation and verification
    #[arg(long)]
    no_check: bool,
    /// Release build (optimized); the later of --release/--debug wins
    #[arg(long, overrides_with = "debug")]
    release: bool,
    /// Debug build (default); the later of --release/--debug wins
    #[arg(long, overrides_with = "release")]
    debug: bool,
    /// Optimization level 0-2 (0=none, 1=speed, 2=speed_and_size).
    /// `-O2` is the attached shorthand.
    #[arg(short = 'O', long = "opt-level", value_name = "n")]
    opt_level: Option<usize>,
    /// Output binary name (default: the project name)
    #[arg(short, long, value_name = "file")]
    out: Option<String>,
    /// Cross-compile for a target triple
    #[arg(long, value_name = "triple")]
    target: Option<String>,
    /// Custom entry symbol (default: main)
    #[arg(long, value_name = "name")]
    entry_point: Option<String>,
    /// Custom linker script (bare-metal / kernel builds)
    #[arg(long, value_name = "path")]
    link_script: Option<String>,
    /// Don't link the C runtime (no_std / bare-metal)
    #[arg(long)]
    no_std: bool,
    /// Route allocations to the non-GC allocator
    #[arg(long)]
    no_gc: bool,
    /// Don't require a main() function (kernel entry)
    #[arg(long)]
    no_main: bool,
    /// Instrument statements for the interactive debugger
    #[arg(long)]
    debugger: bool,
    /// Source line for a breakpoint; repeatable, comma-separated values allowed
    #[arg(
        short = 'b',
        long = "break",
        visible_alias = "breakpoint",
        value_name = "line"
    )]
    breakpoints: Vec<String>,
    /// Arguments passed to the program after `--`
    #[arg(last = true, value_name = "args")]
    program_args: Vec<String>,
}

fn main() {
    let cli = GrapeCli::parse();

    // `grape --version` is an alias for the `grape version` subcommand.
    let command = match (cli.version_flag, cli.command) {
        (true, None) => Some(Commands::Version),
        (_, command) => command,
    };

    let result = match command {
        Some(Commands::Init) => cmd_init(),
        Some(Commands::Add { deps, optional }) => cmd_add(&deps, optional),
        Some(Commands::Remove { names }) => cmd_remove(&names),
        Some(Commands::Update { name, latest }) => cmd_update(name.as_deref(), latest),
        Some(Commands::List) => cmd_list(),
        Some(Commands::Run(args)) => cmd_run(&args),
        Some(Commands::Debug(args)) => cmd_debug(&args),
        Some(Commands::Build(args)) => cmd_build(&args),
        Some(Commands::Clean) => cmd_clean(),
        Some(Commands::Version) => {
            println!("Grape version: 0.2.0, binding with Gobol 0.2.0");
            Ok(())
        }
        // `grape` without any subcommand prints the help (exit 0), exactly
        // like the old hand-rolled dispatch.
        None => {
            let _ = GrapeCli::command().print_help();
            Ok(())
        }
    };

    if let Err(e) = result {
        eprintln!("{} {}", "Error:".red().bold(), e);
        eprintln!();
        report_failed_deps();
        std::process::exit(1);
    }

    report_failed_deps();
}

// ============ 命令实现 ============

fn cmd_init() -> Result<()> {
    if Path::new(GRAPE_TOML).exists() {
        return Err(GrapeError::AlreadyExists(
            "grape.toml already exists".to_string(),
        ));
    }

    println!("Initializing new Gobol project...");

    let current_dir = std::env::current_dir().map_err(GrapeError::Io)?;
    let project_name = current_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("project")
        .to_string();

    print!("Author name (optional): ");
    io::stdout().flush().unwrap();
    let mut author = String::new();
    io::stdin().read_line(&mut author).ok();
    let author = author.trim();

    let authors = if author.is_empty() {
        None
    } else {
        Some(vec![author.to_string()])
    };

    let config = GrapeToml {
        project: Project {
            name: project_name,
            version: "0.1.0".to_string(),
            entry: Some("src/main.gbl".to_string()),
            authors,
            description: None,
            license: None,
        },
        dependencies: HashMap::new(),
        build: None,
        optimize: None,
    };

    let toml_str = toml::to_string_pretty(&config).map_err(|e| GrapeError::Toml(e.to_string()))?;
    fs::write(GRAPE_TOML, toml_str).map_err(GrapeError::Io)?;
    fs::create_dir_all(packages_dir()).map_err(GrapeError::Io)?;
    fs::create_dir_all("src").map_err(GrapeError::Io)?;

    println!(" Project initialized successfully");

    if !Path::new("src/main.gbl").exists() {
        let content = r#"
func main() {
    io::println("Hello, World!");
}
"#;
        fs::write("src/main.gbl", content).map_err(GrapeError::Io)?;
        println!("✓ Created example entry file: src/main.gbl");
    }

    println!("\nNext steps:");
    println!("  1. Edit grape.toml to configure your project");
    println!("  2. Add your Gobol modules in src/ (e.g. src/utils.gbl)");
    println!("  3. Add dependencies: grape add user/repo@tag");
    println!("  4. Run your program: grape run");

    Ok(())
}

fn cmd_add(deps: &[String], optional: bool) -> Result<()> {
    let mut config = read_grape_toml()?;

    for dep in deps {
        println!(" Adding dependency: {}", dep);

        let (repo, tag) = dep.split_once('@').ok_or_else(|| {
            GrapeError::InvalidDependency(format!(
                "Invalid format '{}'. Expected: user/repo@tag",
                dep
            ))
        })?;

        let parts: Vec<&str> = repo.split('/').collect();
        if parts.len() != 2 {
            return Err(GrapeError::InvalidDependency(format!(
                "Invalid repo format '{}'. Expected: user/repo",
                repo
            )));
        }

        let var_name = parts[1].to_string();

        if config.dependencies.contains_key(&var_name) {
            return Err(GrapeError::AlreadyExists(format!(
                "Dependency '{}' already exists. Use 'grape update {}' to update",
                var_name, var_name
            )));
        }

        // Validate the tag exists on the remote before attempting download.
        let spec = DependencySpec {
            repo: repo.to_string(),
            tag: tag.to_string(),
            path: None,
            optional: if optional { Some(true) } else { None },
        };

        if !tag_exists_remote(&spec) {
            return Err(GrapeError::NetworkError {
                dep: var_name.clone(),
                reason: format!("Tag '{}' not found on remote {}", tag, spec.git_url()),
            });
        }

        println!("   Downloading from {}", spec.git_url());
        match download_package(&spec) {
            Ok(()) => {
                println!("   Downloaded to {}", spec.local_path().display());
            }
            Err(e) => {
                let msg = format!("{}", e);
                eprintln!("  {} {}", " Failed:".red(), msg.red());
                log_failed_dep(&var_name, &msg);
                continue;
            }
        }

        config.dependencies.insert(var_name.clone(), spec);
        println!("   Added dependency: {}", var_name);
    }

    save_grape_toml(&config)?;
    update_lock_file(&config)?;

    println!(" Dependencies processed");
    Ok(())
}

fn cmd_remove(names: &[String]) -> Result<()> {
    let mut config = read_grape_toml()?;

    for dep in names {
        if config.dependencies.remove(dep).is_some() {
            println!(" Removed dependency: {}", dep);

            let local_path = packages_dir().join(dep);
            if local_path.exists() {
                fs::remove_dir_all(&local_path).map_err(GrapeError::Io)?;
                println!("  Removed local files: {}", local_path.display());
            }

            let lib_path = lib_dir().join(dep);
            if lib_path.exists() {
                fs::remove_dir_all(&lib_path).map_err(GrapeError::Io)?;
            }
        } else {
            println!(" Dependency not found: {}", dep);
        }
    }

    save_grape_toml(&config)?;
    update_lock_file(&config)?;

    println!(" Dependencies removed successfully");
    Ok(())
}

fn cmd_update(name: Option<&str>, use_latest: bool) -> Result<()> {
    let mut config = read_grape_toml()?;

    if use_latest {
        println!(" Fetching latest tags from GitHub...");
    } else {
        println!(" Updating dependencies...");
    }

    let deps_to_update: Vec<(String, DependencySpec)> = if let Some(name) = name {
        if let Some(spec) = config.dependencies.get(name).cloned() {
            vec![(name.to_string(), spec)]
        } else {
            return Err(GrapeError::NotFound(format!(
                "Dependency '{}' not found",
                name
            )));
        }
    } else {
        config.dependencies.clone().into_iter().collect()
    };

    let mut any_change = false;

    for (name, mut spec) in deps_to_update {
        if let Some(path) = &spec.path {
            println!("  Using local path dependency {}: {}", name, path);
            continue;
        }

        if use_latest {
            match fetch_latest_tag(&spec.repo) {
                Ok(latest_tag) if latest_tag != spec.tag => {
                    println!(
                        "  {} {}: {} → {}",
                        name,
                        "upgrading".yellow(),
                        spec.tag,
                        latest_tag.green()
                    );
                    spec.tag = latest_tag;
                    config.dependencies.insert(name.clone(), spec.clone());
                    any_change = true;
                }
                Ok(_) => {
                    println!("  {} is already at the latest version ({})", name, spec.tag);
                }
                Err(e) => {
                    eprintln!("  Could not fetch latest tag for {}: {}", name, e);
                }
            }
        }

        println!("  Updating {}@{}", name, spec.tag);

        let local_path = spec.local_path();
        if local_path.exists() {
            fs::remove_dir_all(&local_path).map_err(GrapeError::Io)?;
        }

        match download_package(&spec) {
            Ok(()) => println!("   Updated {}", name),
            Err(e) => {
                let msg = format!("{}", e);
                eprintln!("  {} {}", " Failed:".red(), msg.red());
                log_failed_dep(&name, &msg);
            }
        }
    }

    if any_change || use_latest {
        save_grape_toml(&config)?;
    }
    update_lock_file(&config)?;

    if any_change {
        println!(" grape.toml updated with latest versions. Please review the changes.");
    }
    println!(" Dependencies updated successfully");
    Ok(())
}

fn cmd_list() -> Result<()> {
    let config = read_grape_toml()?;

    if config.dependencies.is_empty() {
        println!("No dependencies found.");
        println!("Add one with: grape add user/repo@tag");
        return Ok(());
    }

    println!("Dependencies:");
    for (name, spec) in &config.dependencies {
        let optional = if spec.optional.unwrap_or(false) {
            " (optional)"
        } else {
            ""
        };
        if let Some(path) = &spec.path {
            println!("     {} = path: {}{}", name, path, optional);
            let package_path = spec.package_root(Path::new("."));
            if package_path.exists() {
                println!("        Local path available");
            } else {
                println!("        Local path not found");
            }
        } else {
            println!("     {} = {}{}", name, spec.repo, optional);
            println!("       tag: {}", spec.tag);

            let local_path = spec.local_path();
            if local_path.exists() {
                println!("        Downloaded");
            } else {
                println!("        Not downloaded (run 'grape update' to download)");
            }
        }
    }

    Ok(())
}

// ============ cmd_run — build + optionally execute ============

fn cmd_run(args: &BuildArgs) -> Result<()> {
    // run => compile + execute.
    build_project(args, false)
}

fn cmd_debug(args: &BuildArgs) -> Result<()> {
    build_project(&apply_debug_profile(args), false)
}

/// Apply the debug profile: always a debug build with debugger
/// instrumentation. The profile wins over an explicit `--release` — the old
/// hand-rolled parser inserted `--debug --debugger` right before `--`, i.e.
/// after every user flag — while `--` program args are left untouched.
fn apply_debug_profile(args: &BuildArgs) -> BuildArgs {
    let mut debug_args = args.clone();
    debug_args.debug = true;
    debug_args.release = false;
    debug_args.debugger = true;
    debug_args
}

// ============ cmd_build — independent build command ============

fn cmd_build(args: &BuildArgs) -> Result<()> {
    // build only, never execute.
    build_project(args, true)
}

/// Shared build logic used by both `grape run` and `grape build`.
///
/// * `compile_only`: true for `grape build` (skip execution).
///
/// Merges the `[build]` section of `grape.toml` with CLI overrides (CLI wins),
/// translates the result into `gobol` flags, builds, and — for `grape run` —
/// executes the result (directly on the host, or via QEMU for cross targets).
fn build_project(args: &BuildArgs, compile_only: bool) -> Result<()> {
    let stage_count = if compile_only { 4 } else { 5 };
    if !Path::new(GRAPE_TOML).exists() {
        return Err(GrapeError::NotFound(
            "grape.toml not found. Run 'grape init' first.".to_string(),
        ));
    }

    println!("[1/{stage_count}] Checking project configuration");
    let config = read_grape_toml()?;
    let cli = args;
    let breakpoints = normalize_breakpoints(&cli.breakpoints)?;

    // Merge the manifest's optional [build] section with CLI overrides.
    let build_cfg = config.build.clone().unwrap_or_default();

    // Build mode: `--debug` is the default; `--release` switches to the
    // optimized profile. clap's overrides_with makes the later of the two
    // flags win, matching the old hand-rolled parser's last-wins rule.
    let release = match (cli.release, cli.debug) {
        (true, false) => true,
        (_, _) => false,
    };

    // Validate optimization levels up front: CLI -O and the [optimize]
    // section must be 0–2.
    if let Some(lvl) = cli.opt_level
        && lvl > 2
    {
        return Err(GrapeError::BadConfig(format!(
            "invalid optimization level {} (must be 0, 1, or 2)",
            lvl
        )));
    }
    if let Some(opt) = &config.optimize
        && let Err(e) = opt.validate()
    {
        return Err(GrapeError::BadConfig(format!("[optimize] {}", e)));
    }

    let resolved = build_cfg.resolve(
        cli.target.as_deref(),
        cli.entry_point.as_deref(),
        cli.link_script.as_deref(),
        release,
        cli.no_std,
        cli.no_gc,
        cli.opt_level,
        &config.optimize,
    );

    let out_name = cli
        .out
        .clone()
        .unwrap_or_else(|| config.project.name.clone());

    // Lock file management
    if !cli.no_check && !Path::new(GRAPE_LOCK).exists() {
        if cli.verbose {
            println!("grape.lock not found, generating...");
        }
        update_lock_file(&config)?;
    } else if !cli.no_check {
        verify_lock_file(&config)?;
    }

    let entry_file = config.project.entry.as_deref().ok_or_else(|| {
        GrapeError::BadConfig(
            "root project must define [project].entry; dependency projects may omit it".to_string(),
        )
    })?;
    if !Path::new(entry_file).exists() {
        return Err(GrapeError::NotFound(format!(
            "Entry file '{}' not found.",
            entry_file
        )));
    }

    // Resolve dependencies into lib/<name>/
    println!("[2/{stage_count}] Resolving dependencies");
    let project_root = std::env::current_dir().map_err(GrapeError::Io)?;
    let mut resolved_deps: HashSet<PathBuf> = HashSet::new();
    resolve_dependencies(&config, &project_root, &mut resolved_deps, cli.verbose)?;
    let effective_config = collect_dependency_manifests(&config, &project_root)?;

    let mut lib_paths = build_lib_paths(&effective_config, &project_root)?;

    // Always include the std library path so that `import std` resolves
    // correctly regardless of where the project lives.
    if let Some(std_path) = find_std_path()
        && !lib_paths.contains(&std_path)
    {
        lib_paths.push(std_path);
    }

    if cli.verbose {
        println!("Project: {}", config.project.name);
        println!("Entry: {}", entry_file);
        println!("Output: {}", out_name);
        println!("Target: {}", resolved.target_or_host());
        println!("Lib paths: {:?}", lib_paths);
    }

    // Build the final executable name. Output path spec:
    //   target/{target_triple}/{debug|release}/{project_name}
    // The plain `-o <name>` path is kept when the user passed it explicitly;
    // otherwise we emit into the canonical target dir so cross builds don't
    // clobber host builds of the same project.
    let profile = if resolved.release { "release" } else { "debug" };
    let target_triple = resolved.target_or_host();
    let target_dir = Path::new("target").join(&target_triple).join(profile);
    let exe_name = gobol::cranelift::ensure_exe_extension(&target_triple, &out_name);
    let final_out: PathBuf = if cli.out.is_some() {
        // User asked for a specific path; honour it (still add .exe on Windows).
        PathBuf::from(gobol::cranelift::ensure_exe_extension(
            &target_triple,
            &out_name,
        ))
    } else {
        fs::create_dir_all(&target_dir).map_err(GrapeError::Io)?;
        target_dir.join(&exe_name)
    };

    // ===== Windows toolchain auto-adaptation =====
    // Before spawning `gobol build`, make sure a C/C++ toolchain is
    // reachable for Windows targets: the backend links with `link.exe`
    // (MSVC) or `gcc.exe` (MinGW), which are usually NOT on PATH in a
    // plain shell. This locates MSVC via vswhere + vcvarsall.bat (or
    // MinGW via gcc.exe) and returns the env overlay to apply below. It
    // is a no-op for non-Windows targets, so Unix builds are untouched.
    let toolchain =
        gobol::toolchain::detect_for_target(&target_triple).map_err(GrapeError::CommandFailed)?;
    if let Some(tc) = &toolchain
        && cli.verbose
    {
        println!(
            "Toolchain: {:?} (extra link arg: {})",
            tc.kind, tc.winsock_lib
        );
    }

    // Invoke gobol, translating the resolved build options into flags.
    let mut cmd = process::Command::new("gobol");
    cmd.arg("build")
        .arg(entry_file)
        .arg("-o")
        .arg(final_out.to_string_lossy().as_ref());
    if cli.debugger {
        cmd.arg("--debugger");
    }
    if resolved.release {
        cmd.arg("--release");
    } else {
        cmd.arg("--debug");
    }
    cmd.arg("--opt-level").arg(resolved.opt_level.to_string());
    if let Some(t) = &resolved.target {
        cmd.arg("--target").arg(t);
    }
    if let Some(ep) = &resolved.entry_point {
        cmd.arg("--entry-point").arg(ep);
    }
    if let Some(ls) = &resolved.link_script {
        cmd.arg("--link-script").arg(ls);
    }
    if resolved.no_std {
        cmd.arg("--no-std");
    }
    if resolved.no_gc {
        cmd.arg("--no-gc");
    }
    if resolved.no_main {
        cmd.arg("--no-main");
    }
    for path in &lib_paths {
        cmd.arg("--lib-path").arg(path);
    }
    // Inject the Winsock library (ws2_32) that the C runtime pulls in
    // transitively via std/runtime/net.c. The compiler formats the base
    // name per linker kind: `ws2_32.lib` for MSVC, `-lws2_32` for MinGW.
    // Only Windows targets need it; toolchain is None on Unix.
    if let Some(tc) = &toolchain {
        cmd.arg("--link-arg").arg(&tc.winsock_lib);
    }
    if cli.verbose {
        cmd.arg("--verbose");
    }

    // Replay the toolchain env (PATH/INCLUDE/LIB/LIBPATH for MSVC, or the
    // MinGW-augmented PATH) onto the gobol subprocess. gobol inherits the
    // env by default; `Command::env` overlays individual vars on top.
    if let Some(tc) = &toolchain {
        for (k, v) in &tc.env {
            cmd.env(k, v);
        }
    }

    println!("[3/{stage_count}] Compiling {}", config.project.name);
    let output = cmd.output().map_err(|e| {
        GrapeError::CommandFailed(format!(
            "Failed to run gobol. Make sure gobol is installed. {}",
            e
        ))
    })?;

    if cli.verbose || !output.status.success() {
        print!("{}", String::from_utf8_lossy(&output.stdout));
    }
    if cli.verbose || !output.status.success() || !output.stderr.is_empty() {
        eprint!("{}", String::from_utf8_lossy(&output.stderr));
    }
    if !output.status.success() {
        process::exit(output.status.code().unwrap_or(1));
    }

    println!(
        "[4/{stage_count}] Finished {} -> {}",
        config.project.name,
        final_out.display()
    );

    // Execute the compiled binary unless compile-only.
    if !compile_only {
        println!("[5/{stage_count}] Running {}", final_out.display());
        run_compiled_binary(
            &final_out,
            &target_triple,
            &cli.program_args,
            cli.verbose,
            cli.debugger,
            &breakpoints,
        )?;
    }

    Ok(())
}

/// Run a freshly built binary. On the host target it is executed directly;
/// for cross-compiled targets an appropriate QEMU is invoked automatically
/// (`qemu-<arch>` for Linux user targets, `qemu-system-<arch> -kernel` for
/// bare-metal `*-unknown-none` targets).
fn run_compiled_binary(
    exe: &Path,
    target: &str,
    program_args: &[String],
    verbose: bool,
    debugger: bool,
    breakpoints: &[String],
) -> Result<()> {
    let host = gobol::cranelift::host_target_string();
    if target == host {
        let mut cmd = process::Command::new(exe);
        cmd.args(program_args);
        if debugger {
            cmd.env("GOBOL_DEBUG_START", "1");
            if !breakpoints.is_empty() {
                cmd.env("GOBOL_DEBUG_BREAKPOINTS", breakpoints.join(","));
            }
        }
        let run_status = cmd.status().map_err(|e| {
            GrapeError::CommandFailed(format!("Failed to execute '{}': {}", exe.display(), e))
        })?;
        if !run_status.success() {
            process::exit(run_status.code().unwrap_or(1));
        }
        return Ok(());
    }

    // Cross target — choose a QEMU.
    let arch = target.split('-').next().unwrap_or("");
    let is_bare = gobol::cranelift::target_is_bare_metal(target);
    let qemu = if is_bare {
        format!("qemu-system-{}", arch)
    } else if target.contains("linux") {
        // qemu-user names: qemu-aarch64, qemu-arm, qemu-riscv64, qemu-x86_64
        format!("qemu-{}", arch)
    } else {
        // Non-Linux cross target (e.g. windows-msvc from linux) can't be run
        // directly — report clearly.
        eprintln!(
            "{}",
            format!(
                "Cannot run cross-compiled binary for target '{}' on host. \
                 Built at: {}",
                target,
                exe.display()
            )
            .yellow()
        );
        return Ok(());
    };

    if verbose {
        println!("Cross-running {} via {}", exe.display(), qemu);
    }
    let mut cmd = process::Command::new(&qemu);
    if is_bare {
        // Bare-metal: load the binary as the kernel image.
        cmd.arg("-kernel").arg(exe);
        // A common default: 256M RAM, no graphics.
        cmd.args(["-m", "256", "-nographic"]);
    } else {
        cmd.arg(exe);
    }
    cmd.args(program_args);
    if debugger {
        cmd.env("GOBOL_DEBUG_START", "1");
        if !breakpoints.is_empty() {
            cmd.env("GOBOL_DEBUG_BREAKPOINTS", breakpoints.join(","));
        }
    }
    let run_status = cmd.status().map_err(|e| {
        GrapeError::CommandFailed(format!(
            "Failed to run '{}' ({}). Is QEMU installed? {}",
            qemu,
            exe.display(),
            e
        ))
    })?;
    if !run_status.success() {
        process::exit(run_status.code().unwrap_or(1));
    }
    Ok(())
}

fn normalize_breakpoints(values: &[String]) -> Result<Vec<String>> {
    let mut lines = Vec::new();
    for value in values {
        for item in value.split(',') {
            let line = item.parse::<i32>().map_err(|_| {
                GrapeError::BadConfig(format!(
                    "invalid breakpoint '{}': expected a positive source line",
                    item
                ))
            })?;
            if line <= 0 {
                return Err(GrapeError::BadConfig(
                    "breakpoint lines must be greater than zero".to_string(),
                ));
            }
            lines.push(line);
        }
    }
    lines.sort_unstable();
    lines.dedup();
    Ok(lines.into_iter().map(|line| line.to_string()).collect())
}

fn cmd_clean() -> Result<()> {
    println!("Cleaning build artifacts and cached packages...");

    // Cargo-style: nuke the whole `target/` dir (build artifacts,
    // intermediate .o/.obj, cached dependency packages).
    if target_dir().exists() {
        fs::remove_dir_all(target_dir()).map_err(GrapeError::Io)?;
        println!("  Removed: {}", target_dir().display());
    }

    // Backwards compatibility: remove the legacy `.grape/` cache if it
    // was created by an older grape.
    if Path::new(".grape").exists() {
        fs::remove_dir_all(".grape").map_err(GrapeError::Io)?;
        println!("  Removed: legacy .grape/ cache");
    }

    if Path::new(GRAPE_LOCK).exists() {
        fs::remove_file(GRAPE_LOCK).map_err(GrapeError::Io)?;
        println!("  Removed: grape.lock");
    }

    if Path::new(GRAPE_ERR).exists() {
        fs::remove_file(GRAPE_ERR).map_err(GrapeError::Io)?;
    }

    println!(" Clean completed");
    Ok(())
}

// ============ 辅助函数 ============

fn read_grape_toml() -> Result<GrapeToml> {
    read_grape_toml_at(Path::new(GRAPE_TOML))
}

fn read_grape_toml_at(path: &Path) -> Result<GrapeToml> {
    let contents = fs::read_to_string(path).map_err(GrapeError::Io)?;
    toml::from_str(&contents).map_err(|e| GrapeError::Toml(format!("{}: {}", path.display(), e)))
}

/// Merge a package manifest with a nested manifest. Values from `lower`
/// override values from `upper`; dependency tables are merged recursively.
fn merge_grape_toml(upper: &GrapeToml, lower: &GrapeToml) -> GrapeToml {
    let mut dependencies = upper.dependencies.clone();
    dependencies.extend(lower.dependencies.clone());
    let project = Project {
        name: if lower.project.name.is_empty() {
            upper.project.name.clone()
        } else {
            lower.project.name.clone()
        },
        version: if lower.project.version.is_empty() {
            upper.project.version.clone()
        } else {
            lower.project.version.clone()
        },
        entry: lower
            .project
            .entry
            .clone()
            .or_else(|| upper.project.entry.clone()),
        authors: lower
            .project
            .authors
            .clone()
            .or_else(|| upper.project.authors.clone()),
        description: lower
            .project
            .description
            .clone()
            .or_else(|| upper.project.description.clone()),
        license: lower
            .project
            .license
            .clone()
            .or_else(|| upper.project.license.clone()),
    };
    GrapeToml {
        project,
        dependencies,
        build: lower.build.clone().or_else(|| upper.build.clone()),
        optimize: lower.optimize.clone().or_else(|| upper.optimize.clone()),
    }
}

fn save_grape_toml(config: &GrapeToml) -> Result<()> {
    let toml_str = toml::to_string_pretty(config).map_err(|e| GrapeError::Toml(e.to_string()))?;
    fs::write(GRAPE_TOML, toml_str).map_err(GrapeError::Io)
}

fn read_lock_file() -> Result<GrapeLock> {
    if !Path::new(GRAPE_LOCK).exists() {
        return Ok(GrapeLock {
            version: 1,
            packages: HashMap::new(),
        });
    }
    let contents = fs::read_to_string(GRAPE_LOCK).map_err(GrapeError::Io)?;
    toml::from_str(&contents).map_err(|e| GrapeError::Toml(e.to_string()))
}

fn save_lock_file(lock: &GrapeLock) -> Result<()> {
    let toml_str = toml::to_string_pretty(lock).map_err(|e| GrapeError::Toml(e.to_string()))?;
    fs::write(GRAPE_LOCK, toml_str).map_err(GrapeError::Io)
}

fn update_lock_file(config: &GrapeToml) -> Result<()> {
    let mut lock = read_lock_file()?;

    for (name, spec) in &config.dependencies {
        if spec.path.is_some() {
            lock.packages.remove(name);
            continue;
        }
        let local_path = spec.local_path();
        if local_path.exists()
            && let Ok(commit) = get_current_commit(&local_path)
        {
            lock.packages.insert(
                name.clone(),
                LockedPackage {
                    repo: spec.repo.clone(),
                    tag: spec.tag.clone(),
                    commit,
                },
            );
        }
    }

    save_lock_file(&lock)
}

fn verify_lock_file(config: &GrapeToml) -> Result<()> {
    let lock = read_lock_file()?;

    for (name, spec) in &config.dependencies {
        if spec.path.is_some() {
            continue;
        }
        if let Some(locked) = lock.packages.get(name)
            && locked.tag != spec.tag
        {
            println!(
                " Warning: {} version mismatch (grape.toml: {}, grape.lock: {})",
                name, spec.tag, locked.tag
            );
            println!("  Run 'grape update' to sync");
        }
    }

    Ok(())
}

// ============ 依赖解析 ============

fn resolve_dependencies(
    config: &GrapeToml,
    project_root: &Path,
    resolved: &mut HashSet<PathBuf>,
    verbose: bool,
) -> Result<()> {
    for (name, spec) in &config.dependencies {
        validate_dependency(name, spec)?;
        let package_root = spec.package_root(project_root);
        if spec.path.is_none() {
            if !package_root.exists() {
                match download_package(spec) {
                    Ok(()) => {}
                    Err(e) => {
                        let msg = format!("{}", e);
                        eprintln!("   Failed to download {}: {}", name, msg.red());
                        log_failed_dep(name, &msg);
                        continue; // don't block the build for one failed dep
                    }
                }
            }

            // Materialise Git dependencies into the legacy lib/<name>/ location.
            let lib_dest = spec.lib_material_path();
            if !lib_dest.exists()
                && let Err(e) = fs::create_dir_all(&lib_dest)
            {
                eprintln!("Warning: could not create {}: {}", lib_dest.display(), e);
            }
        } else if !package_root.is_dir() {
            return Err(GrapeError::NotFound(format!(
                "Local dependency '{}' path is not a directory: {}",
                name,
                package_root.display()
            )));
        }

        let package_root = fs::canonicalize(&package_root).map_err(GrapeError::Io)?;
        if !resolved.insert(package_root.clone()) {
            continue;
        }

        if verbose {
            println!("   Resolved {} from {}", name, package_root.display());
        }

        let sub_toml = package_root.join(GRAPE_TOML);
        if sub_toml.exists() {
            let sub_config = read_grape_toml_at(&sub_toml)?;
            resolve_dependencies(&sub_config, &package_root, resolved, verbose)?;
        }
    }
    Ok(())
}

// ============ 包下载 ============

fn download_package(spec: &DependencySpec) -> Result<()> {
    let git_url = spec.git_url();
    let tag = &spec.tag;
    let target_dir = spec.local_path();

    if target_dir.exists() {
        return Ok(());
    }

    if let Some(parent) = target_dir.parent() {
        fs::create_dir_all(parent).map_err(GrapeError::Io)?;
    }

    println!("  Cloning {} (tag: {})", git_url, tag);

    match clone_tag_shallow(&git_url, tag, &target_dir) {
        Ok(()) => {
            println!("   Successfully cloned");
            Ok(())
        }
        Err(_shallow_err) => {
            println!("  Shallow clone failed, retrying with full clone...",);
            clone_tag_full(&git_url, tag, &target_dir)?;
            println!("   Successfully cloned with full clone");
            Ok(())
        }
    }
}

fn clone_tag_shallow(git_url: &str, tag: &str, target_dir: &Path) -> Result<()> {
    let status = std::process::Command::new("git")
        .args([
            "clone",
            "--depth",
            "1",
            "--branch",
            tag,
            git_url,
            target_dir.to_str().unwrap(),
        ])
        .status()
        .map_err(|_| GrapeError::CommandFailed("git not found".to_string()))?;

    if status.success() {
        Ok(())
    } else {
        Err(GrapeError::CommandFailed(format!(
            "Failed to shallow-clone tag {}",
            tag
        )))
    }
}

fn clone_tag_full(git_url: &str, tag: &str, target_dir: &Path) -> Result<()> {
    let repo = Repository::clone(git_url, target_dir).map_err(GrapeError::Git)?;

    let tag_ref_name = format!("refs/tags/{}", tag);
    let branch_ref_name = format!("refs/heads/{}", tag);

    let commit_id = {
        if let Ok(reference) = repo.find_reference(&tag_ref_name) {
            let annotated = repo
                .reference_to_annotated_commit(&reference)
                .map_err(GrapeError::Git)?;
            annotated.id()
        } else if let Ok(reference) = repo.find_reference(&branch_ref_name) {
            let annotated = repo
                .reference_to_annotated_commit(&reference)
                .map_err(GrapeError::Git)?;
            annotated.id()
        } else {
            return Err(GrapeError::NotFound(format!(
                "Tag/branch '{}' not found",
                tag
            )));
        }
    };

    let commit = repo.find_commit(commit_id).map_err(GrapeError::Git)?;
    repo.reset(commit.as_object(), ResetType::Hard, None)
        .map_err(GrapeError::Git)?;

    Ok(())
}

fn get_current_commit(repo_path: &Path) -> Result<String> {
    let repo = Repository::open(repo_path).map_err(GrapeError::Git)?;
    let head = repo.head().map_err(GrapeError::Git)?;
    let commit_id = head
        .target()
        .ok_or_else(|| GrapeError::NotFound("No commit found".to_string()))?;
    Ok(commit_id.to_string())
}

// ============ Tag 验证与获取 ============

/// Check whether a tag exists on the remote without cloning.
fn tag_exists_remote(spec: &DependencySpec) -> bool {
    let output = std::process::Command::new("git")
        .args(["ls-remote", "--tags", &spec.git_url(), &spec.tag])
        .output();

    match output {
        Ok(o) => {
            // git ls-remote outputs refs/tags/<name>^{} if found
            !String::from_utf8_lossy(&o.stdout).trim().is_empty()
        }
        Err(_) => {
            // Can't reach remote — let the actual download decide.
            true
        }
    }
}

/// Fetch the latest tag from a GitHub repository using `git ls-remote`.
fn fetch_latest_tag(repo: &str) -> std::result::Result<String, String> {
    let git_url = format!("https://github.com/{}.git", repo);
    let output = std::process::Command::new("git")
        .args(["ls-remote", "--tags", "--refs", &git_url])
        .output()
        .map_err(|e| format!("git ls-remote failed: {}", e))?;

    if !output.status.success() {
        return Err("git ls-remote exited with error".to_string());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut tags: Vec<&str> = stdout
        .lines()
        .filter_map(|line| {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() >= 2 {
                parts[1].strip_prefix("refs/tags/")
            } else {
                None
            }
        })
        .filter(|t| !t.ends_with("^{}")) // skip peeled tags
        .collect();

    if tags.is_empty() {
        return Err("no tags found".to_string());
    }

    // Simple semver-aware sort: prefer `v1.2.3` or `1.2.3` patterns.
    tags.sort_by(|a, b| compare_tags(b, a));

    Ok(tags[0].to_string())
}

fn compare_tags(a: &str, b: &str) -> std::cmp::Ordering {
    let a_clean = a.trim_start_matches('v');
    let b_clean = b.trim_start_matches('v');

    let a_parts: Vec<u32> = a_clean
        .split('.')
        .filter_map(|s| s.parse::<u32>().ok())
        .collect();
    let b_parts: Vec<u32> = b_clean
        .split('.')
        .filter_map(|s| s.parse::<u32>().ok())
        .collect();

    a_parts.cmp(&b_parts)
}

// ============ 库路径构建 ============

/// Find a library search path that allows `import std` to resolve.
/// Returns the *parent* directory of the `std/` folder so that
/// `resolve_module_file("std")` can find `<path>/std/mod.gbl`.
///
/// Priority: the project under development first (CWD, then the checkout
/// the grape executable was built in), the explicitly installed copy
/// (`GOBOL_INSTALL_DIR` / `GOBOL_HOME`) last.  A developer running grape
/// from a source checkout must shadow a stale installed std — otherwise
/// builds link against the old C runtime instead of the workspace's.
fn find_std_path() -> Option<PathBuf> {
    let candidates: Vec<PathBuf> = {
        let mut v = Vec::new();

        // 1. Relative to the current working directory.
        if let Ok(cwd) = std::env::current_dir() {
            if cwd.join("std").exists() {
                v.push(cwd.clone());
            }
            if cwd.join("lib").join("std").exists() {
                v.push(cwd.join("lib"));
            }
            if let Some(parent) = cwd.parent()
                && parent.join("std").exists()
            {
                v.push(parent.to_path_buf());
            }
        }

        // 2. Relative to the grape executable.
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            // target/debug/ → project_root/  (std/ is at project root)
            let p = dir
                .parent()
                .and_then(|d| d.parent())
                .filter(|d| d.join("std").exists())
                .map(|d| d.to_path_buf());
            if let Some(p) = p {
                v.push(p);
            }

            if let Some(parent) = dir.parent() {
                // Installed libraries live in ~/.gobol/lib/std.
                let lib = parent.join("lib");
                if lib.join("std").exists() {
                    v.push(lib);
                }
                // Keep the old ~/.gobol/std layout as a fallback.
                if parent.join("std").exists() {
                    v.push(parent.to_path_buf());
                }
            }
        }

        // 3. Explicit install roots. GOBOL_HOME is retained as a supported
        //    alias because the installer has historically used both names.
        //    Checked last: a developer's checkout must shadow a stale
        //    installed copy.
        for key in ["GOBOL_INSTALL_DIR", "GOBOL_HOME"] {
            if let Ok(dir) = std::env::var(key) {
                v.extend(install_std_paths(&PathBuf::from(dir)));
            }
        }

        v
    };

    candidates.into_iter().next()
}

fn install_std_paths(install_dir: &Path) -> Vec<PathBuf> {
    [install_dir.join("lib"), install_dir.to_path_buf()]
        .into_iter()
        .filter(|path| path.join("std").is_dir())
        .collect()
}

fn build_lib_paths(config: &GrapeToml, project_root: &Path) -> Result<Vec<PathBuf>> {
    let mut paths: Vec<PathBuf> = Vec::new();

    let project_src = project_root.join("src");
    if project_src.is_dir() {
        paths.push(project_src);
    }

    // Keep supporting modules in the legacy project lib/ directory.
    let project_lib = project_root.join(lib_dir());
    if project_lib.is_dir() {
        paths.push(project_lib);
    }

    for (var_name, spec) in &config.dependencies {
        validate_dependency(var_name, spec)?;
        if spec.path.is_some() {
            let package_root = spec.package_root(project_root);
            if !package_root.is_dir() {
                return Err(GrapeError::NotFound(format!(
                    "Local dependency '{}' path is not a directory: {}",
                    var_name,
                    package_root.display()
                )));
            }
            let src = package_root.join("src");
            if src.is_dir() && !paths.contains(&src) {
                paths.push(src);
            }
            if !paths.contains(&package_root) {
                paths.push(package_root);
            }
            continue;
        }

        // Preference 1: materialised lib/<name>/
        let mat = spec.lib_material_path();
        if mat.exists() {
            paths.push(mat);
        }

        // Preference 2: package cache src/
        let cache_src = spec.local_path().join("src");
        if cache_src.exists() {
            paths.push(cache_src);
        }

        // Preference 3: package cache root
        let cache_root = spec.local_path();
        if cache_root.exists() {
            paths.push(cache_root);
        }

        // legacy: direct lib/<name> for compat
        let legacy_lib = project_root.join(lib_dir()).join(var_name);
        if legacy_lib.exists() && !paths.contains(&legacy_lib) {
            paths.push(legacy_lib);
        }
    }

    Ok(paths)
}

// ============ 测试 ============

#[cfg(test)]
mod tests {
    use super::*;

    // ---- 路径测试 ----

    #[test]
    fn test_dependency_local_path() {
        let spec = DependencySpec {
            repo: "test/repo".to_string(),
            tag: "1.0.0".to_string(),
            path: None,
            optional: None,
        };
        assert_eq!(spec.git_url(), "https://github.com/test/repo.git");
        assert_eq!(spec.local_name(), "repo");
        assert_eq!(
            spec.local_path(),
            PathBuf::from("target")
                .join("grape")
                .join("packages")
                .join("repo")
        );
        assert_eq!(spec.lib_material_path(), PathBuf::from("lib").join("repo"));
    }

    #[test]
    fn test_local_path_cross_platform() {
        let spec = DependencySpec {
            repo: "github/user/my-lib".to_string(),
            tag: "v2.0.0".to_string(),
            path: None,
            optional: None,
        };
        let p = spec.local_path();
        // Must be relative (not hardcoded to a specific OS root).
        assert!(p.is_relative(), "path should be relative, got {:?}", p);
        // Must use PathBuf join semantics (components, not string fmt).
        let comps: Vec<_> = p.components().collect();
        assert!(
            comps.len() >= 4,
            "expected at least 4 components, got {:?}",
            comps
        );
        // Verify the expected logical structure: target → grape → packages → name
        assert_eq!(comps[0].as_os_str(), "target");
        assert_eq!(comps[1].as_os_str(), "grape");
        assert_eq!(comps[2].as_os_str(), "packages");
        assert_eq!(comps[3].as_os_str(), "my-lib");
    }

    #[test]
    fn installed_std_search_paths_include_lib_layout() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("grape-stdlib-paths-{unique}"));
        let std_dir = root.join("lib").join("std");
        fs::create_dir_all(&std_dir).unwrap();

        assert_eq!(install_std_paths(&root), vec![root.join("lib")]);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn test_lib_paths_uses_pathbuf() {
        let config = GrapeToml {
            project: Project {
                name: "test".into(),
                version: "0.1.0".into(),
                entry: Some("main.gbl".into()),
                authors: None,
                description: None,
                license: None,
            },
            dependencies: {
                let mut m = HashMap::new();
                m.insert(
                    "repo".into(),
                    DependencySpec {
                        repo: "test/repo".into(),
                        tag: "1.0.0".into(),
                        path: None,
                        optional: None,
                    },
                );
                m
            },
            build: None,
            optimize: None,
        };
        let paths = build_lib_paths(&config, Path::new(".")).unwrap();
        // All paths must be relative (no hardcoded separators).
        for p in &paths {
            assert!(p.is_relative(), "expected relative path, got {:?}", p);
        }
    }

    #[test]
    fn dependency_manifest_entry_is_optional() {
        let config: GrapeToml = toml::from_str(
            r#"
                    [project]
                    name = "library"
                    version = "1.0.0"
                "#,
        )
        .expect("dependency manifest without entry should parse");
        assert_eq!(config.project.entry, None);
    }

    #[test]
    fn path_dependencies_load_src_and_resolve_nested_paths_from_the_package() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("grape-path-deps-{unique}"));
        let app = root.join("app");
        let http = root.join("http");
        let common = root.join("common");
        fs::create_dir_all(app.join("src")).unwrap();
        fs::create_dir_all(http.join("src")).unwrap();
        fs::create_dir_all(common.join("src")).unwrap();
        fs::write(
            app.join(GRAPE_TOML),
            format!(
                "[project]\nname = \"app\"\nversion = \"0.1.0\"\nentry = \"src/main.gbl\"\n[dependencies]\nhttp = {{ path = \"{}\" }}\n",
                Path::new("../http").display()
            ),
        )
        .unwrap();
        fs::write(
            http.join(GRAPE_TOML),
            "[project]\nname = \"http\"\nversion = \"0.1.0\"\n[dependencies]\ncommon = { path = \"../common\" }\n",
        )
        .unwrap();
        fs::write(
            common.join(GRAPE_TOML),
            "[project]\nname = \"common\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();

        let config = read_grape_toml_at(&app.join(GRAPE_TOML)).unwrap();
        let mut resolved = HashSet::new();
        resolve_dependencies(&config, &app, &mut resolved, false).unwrap();
        assert!(resolved.contains(&fs::canonicalize(&http).unwrap()));
        assert!(resolved.contains(&fs::canonicalize(&common).unwrap()));

        let effective = collect_dependency_manifests(&config, &app).unwrap();
        let paths = build_lib_paths(&effective, &app).unwrap();
        let includes_path = |expected: &Path| {
            let expected = fs::canonicalize(expected).unwrap();
            paths
                .iter()
                .any(|path| fs::canonicalize(path).ok().as_ref() == Some(&expected))
        };
        assert!(includes_path(&http.join("src")));
        assert!(includes_path(&common.join("src")));
        assert!(includes_path(&http));
        assert!(includes_path(&common));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn path_dependency_manifest_deserializes_without_git_fields() {
        let config: GrapeToml = toml::from_str(
            r#"
                [project]
                name = "app"
                version = "0.1.0"
                [dependencies]
                http = { path = "../http" }
            "#,
        )
        .unwrap();
        let spec = &config.dependencies["http"];
        assert_eq!(spec.path.as_deref(), Some("../http"));
        assert!(validate_dependency("http", spec).is_ok());
    }

    #[test]
    fn nested_manifest_values_override_parent_values() {
        let parent: GrapeToml = toml::from_str(
            r#"
                    [project]
                    name = "parent"
                    version = "1.0.0"
                    entry = "main.gbl"
                    [dependencies]
                    alpha = { repo = "user/alpha", tag = "1.0.0" }
                "#,
        )
        .unwrap();
        let child: GrapeToml = toml::from_str(
            r#"
                    [project]
                    name = "child"
                    version = "2.0.0"
                    [dependencies]
                    alpha = { repo = "user/alpha", tag = "2.0.0" }
                    beta = { repo = "user/beta", tag = "1.0.0" }
                "#,
        )
        .unwrap();

        let merged = merge_grape_toml(&parent, &child);
        assert_eq!(merged.project.name, "child");
        assert_eq!(merged.project.entry.as_deref(), Some("main.gbl"));
        assert_eq!(merged.dependencies["alpha"].tag, "2.0.0");
        assert!(merged.dependencies.contains_key("beta"));
    }

    // ---- Tag 解析测试 ----

    #[test]
    fn test_tag_comparison_semver() {
        assert_eq!(compare_tags("1.0.0", "0.9.0"), std::cmp::Ordering::Greater);
        assert_eq!(
            compare_tags("v2.0.0", "v1.9.9"),
            std::cmp::Ordering::Greater
        );
        assert_eq!(compare_tags("0.1.0", "0.1.0"), std::cmp::Ordering::Equal);
        assert_eq!(compare_tags("v1.0.0", "1.0.0"), std::cmp::Ordering::Equal);
        assert_eq!(compare_tags("0.1.0", "0.2.0"), std::cmp::Ordering::Less);
    }

    // ---- 依赖解析测试 ----

    #[test]
    fn test_dependency_parsing() {
        let dep = "user/repo@1.0.0";
        let (repo, tag) = dep.split_once('@').unwrap();
        assert_eq!(repo, "user/repo");
        assert_eq!(tag, "1.0.0");
    }

    #[test]
    fn test_dependency_parsing_with_v() {
        let dep = "gobol-org/math@v0.3.1";
        let parts: Vec<&str> = dep.split_once('@').unwrap().0.split('/').collect();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[1], "math");
    }

    // ---- build 参数测试 ----

    /// Parse a grape command line through the real clap parser and return
    /// the `BuildArgs` of the `build`/`run`/`debug` subcommand.
    fn parse_build_args(argv: Vec<&str>) -> BuildArgs {
        match GrapeCli::parse_from(argv).command.expect("subcommand") {
            Commands::Build(args) | Commands::Run(args) | Commands::Debug(args) => args,
            other => panic!("expected a build-like subcommand, got {other:?}"),
        }
    }

    #[test]
    fn test_build_args_detection() {
        let args = parse_build_args(vec!["grape", "build", "--release", "-o", "mybin"]);
        assert!(args.release);
        assert_eq!(args.out, Some("mybin".to_string()));
    }

    #[test]
    fn test_parse_build_args_opt_level() {
        let args = parse_build_args(vec!["grape", "build", "-O2"]);
        assert_eq!(args.opt_level, Some(2));

        let args = parse_build_args(vec!["grape", "build", "-O0"]);
        assert_eq!(args.opt_level, Some(0));

        // No -O flag → None.
        let args = parse_build_args(vec!["grape", "build"]);
        assert_eq!(args.opt_level, None);

        // `--opt-level` long form mirrors gobol-cli.
        let args = parse_build_args(vec!["grape", "build", "--opt-level", "1"]);
        assert_eq!(args.opt_level, Some(1));
    }

    #[test]
    fn test_run_args_detection() {
        match GrapeCli::parse_from(vec!["grape", "run", "--verbose"]).command {
            Some(Commands::Run(args)) => assert!(args.verbose),
            other => panic!("expected the run subcommand, got {other:?}"),
        }
    }

    #[test]
    fn test_release_debug_flags_last_wins() {
        // The later of --release/--debug wins, like the old hand-rolled
        // parser (clap's overrides_with resolves this at parse time).
        let args = parse_build_args(vec!["grape", "build", "--release", "--debug"]);
        assert!(!args.release, "--debug given last should win");

        let args = parse_build_args(vec!["grape", "build", "--debug", "--release"]);
        assert!(args.release, "--release given last should win");
    }

    #[test]
    fn test_debug_command_forces_debug_profile_before_program_args() {
        let args = parse_build_args(vec!["grape", "debug", "--release", "--", "--debug"]);
        let debug_args = apply_debug_profile(&args);

        assert!(!debug_args.release);
        assert!(debug_args.debugger);
        assert_eq!(debug_args.program_args, vec!["--debug"]);
    }

    #[test]
    fn test_breakpoint_arguments_are_normalized() {
        let values = vec!["12,4".to_string(), "12".to_string()];
        assert_eq!(
            normalize_breakpoints(&values).unwrap(),
            vec!["4".to_string(), "12".to_string()]
        );
        assert!(normalize_breakpoints(&["0".to_string()]).is_err());
        assert!(normalize_breakpoints(&["line".to_string()]).is_err());
    }
}
