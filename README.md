# Gobol

[![Rust](https://img.shields.io/badge/rust-1.95%2B-blue.svg)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/license-MIT-red.svg)](LICENSE)
[![Build Status](https://img.shields.io/badge/build-passing-brightgreen.svg)](https://github.com/zhanghaoxvan/gobol)

**Gobol** — A statically-typed, modular programming language with generics support.

**Gobol** — 一门静态类型、支持泛型的模块化编程语言。

---

## 🚀 Quick Start / 快速开始

### Prerequisites / 前置要求

- Rust (1.95+)
- Python (3.7+)
- Git

The installer (install.py) is a lightweight build and setup script — it compiles the Rust binaries and configures your environment. The compiler itself has no Python dependency at runtime.

安装脚本（install.py）是一个轻量级的构建和设置脚本——它编译 Rust 二进制文件并配置环境。编译器本身不依赖 Python 运行时。

### Installation / 安装

```bash
git clone https://github.com/zhanghaoxvan/gobol.git
cd gobol
python3 install.py
```

That's it! The installer will:
- Build the compiler, package manager, and LSP server
- Copy binaries to the installation directory (default `~/.gobol`)
- Add `~/.gobol/bin` to your PATH
- Copy the standard library to `~/.gobol/lib/std`

就是这样！安装程序会：
- 编译编译器、包管理器和 LSP 服务器
- 复制二进制文件到安装目录（默认 `~/.gobol`）
- 添加 `~/.gobol/bin` 到 PATH
- 复制标准库到 `~/.gobol/lib/std`

#### Custom Install Directory / 自定义安装目录

```bash
# Set environment variable to specify installation location / 设置环境变量指定安装位置
export GOBOL_INSTALL_DIR=/my/custom/path
python3 install.py
```

Or enter a custom path when prompted during installation.

或者在安装过程中根据提示输入自定义路径。

#### Options / 选项

| Option / 选项 | Description / 描述 |
|---|---|
| `GOBOL_INSTALL_DIR` env / 环境变量 | Installation directory / 安装目录 |
| `--no-build` | Skip building (use existing binaries) / 跳过编译（使用现有二进制文件）|
| `install` | Build and install without opening the menu / 直接编译安装，不打开菜单 |
| `uninstall --yes` | Remove the installation without prompting / 无提示卸载 |
| `extensions` | Print editor extension installation instructions / 输出编辑器扩展安装说明 |
| `--install-dir PATH` | Override the installation directory / 覆盖安装目录 |
| `--ci` or `--non-interactive` | Run the default install action without prompts / CI 无交互安装 |

For CI, use an explicit command and directory:

```bash
python3 install.py install --ci --install-dir "$HOME/.gobol" --no-build
python3 install.py uninstall --ci --yes --install-dir "$HOME/.gobol"
```

#### Verify Installation / 验证安装

```bash
gobol --version
grape --version
gobol-lsp --version
```

#### Uninstall / 卸载

```bash
python3 install.py
# Select "Uninstall Gobol" from the menu / 选择菜单中的 "Uninstall Gobol"
```

Or manually remove:

或手动删除：

```bash
rm -rf ~/.gobol
# And clean up GOBOL_HOME related lines in .bashrc/.zshrc
# 并清理 .bashrc/.zshrc 中的 GOBOL_HOME 相关行
```

### Verify Installation / 验证安装

```bash
gobol --version
grape --help
```

---

## 📦 Package Manager (Grape) / 包管理器（Grape）

Grape is the package manager for Gobol, similar to Cargo.

Grape 是 Gobol 的包管理器，类似于 Cargo。

```bash
# Initialize a new project (creates src/main.gbl) / 初始化新项目（创建 src/main.gbl）
grape init

# Add a dependency (replace with a real GitHub repository and tag)
# 添加依赖（请替换为真实的 GitHub 仓库和标签）
grape add <owner>/<repo>@<tag>

# Remove a dependency / 移除依赖
grape remove math

# Update dependencies / 更新依赖
grape update

# List all dependencies / 列出所有依赖
grape list

# Run the project / 运行项目
grape run

# Interactive debugger: starts paused; -b sets source line breakpoints
grape debug -b 12,20
# At the prompt: s = step, c = continue, b/d <line> = add/remove breakpoint, q = quit

# Compile to native binary / 编译为原生二进制
grape run --compile

# Clean build artifacts and cached packages / 清理编译产物与缓存包
grape clean

# Show help / 显示帮助
grape help
```

For local development, a dependency can point to another Gobol project:

```toml
[dependencies]
http = { path = "../http" }
```

Relative paths are resolved from the directory containing `grape.toml`.
Grape and the LSP search both the dependency root and its `src/` directory, so
a module such as `src/http.gbl` can be imported with `import http;`. Gobol also
adds `src/` when a project root is supplied with `--lib-path`. Modules placed
directly in the dependency root remain supported. Path dependencies are
compiled from source and are not copied into `lib/`.

Like Cargo, all compilation-local data lives under the project root `target/`:
build artifacts (`target/{triple}/{debug|release}/`), intermediate object files
(`.o`/`.obj`) and cached dependency packages (`target/grape/packages/`).
Gobol also keeps a per-module IR cache under `target/gobol/incremental/`; it
reuses unchanged entry and imported modules' IR while still rerunning semantic
analysis, code generation, and linking. Pass `--no-incremental` to `gobol
build` to disable this cache; `grape clean` removes it with `target/`.

与 Cargo 类似，所有编译相关数据都集中在项目根目录的 `target/` 下：编译产物
（`target/{triple}/{debug|release}/`）、中间目标文件（`.o`/`.obj`）以及依赖包缓存
（`target/grape/packages/`）。Gobol 还会在 `target/gobol/incremental/` 缓存入口模块和
导入模块的 IR；未变化的模块会复用已缓存 IR，但语义分析、代码生成和链接仍会重新执行。
可通过 `gobol build --no-incremental` 关闭缓存；`grape clean` 会随 `target/` 一起清除缓存。

---

## 🏃 Run Gobol Directly / 直接运行 Gobol

```bash
# Build a single file / 编译单个文件
gobol build example.gbl
./example

# Run a single file with verbose build output / 带详细编译输出
gobol build example.gbl --verbose
./example

# Compile to native binary / 编译为原生二进制
gobol example.gbl --compile -o myapp
./myapp
```

On Windows, run the generated `.exe` instead (for example, `.\example.exe`).
The shorthand `gobol example.gbl` is a debug-build alias; it does not execute
the program. Use `grape run` to build and run a project.

在 Windows 上，请运行生成的 `.exe`（例如 `.\example.exe`）。
简写命令 `gobol example.gbl` 只是 Debug 构建的别名，不会运行程序；项目可使用
`grape run` 构建并运行。

---

## 📄 Example / 示例

Create a new project:

创建新项目：

```bash
grape init
```

This will generate a `grape.toml` and a `src/main.gbl` entry file.

这会生成 `grape.toml` 和一个 `src/main.gbl` 入口文件。

Edit `src/main.gbl`:

编辑 `src/main.gbl`：

```gobol
func main() {
    io::println("Hello, Gobol!");
}
```

Then run:

然后运行：

```bash
grape run
```

---

## 📖 Documentation / 文档

- [Language Specification](language.md) — Complete language reference / 完整语言参考
- [Examples](example.gbl) — Sample programs / 示例程序

---

## 📜 License / 许可证

**MIT License**

See [LICENSE](LICENSE) for details.

详见 [LICENSE](LICENSE) 文件。
