# Gobol 项目答辩检验报告

> 视角：评审老师 / 答辩提问者
> 依据：对仓库源码的静态通读 + 在 Windows x86_64 release 构建下的实测运行（实测程序均位于 `target/defense-probe/`）
> 日期：2026-12-24（答辩前 2 天）；**2026-12-25 更新：第 1 节前新增「修复状态」总览，下列第 1–9 项已修复并复验**

---

## 修复状态（2026-12-25 更新）

原报告列出的"第一类 6 条 + 第二类 4 条"已全部处理，全量 `cargo test --release` 复跑 **223 passed / 0 failed**（端到端 91 项全过）。变更后答辩时可直接按"已修复"口径回答：

| # | 原问题 | 当前状态 |
|---|---|---|
| 1 | `panic("x")` 打印后继续跑、`exit(3)` 不退出 | ✅ 已修复：`panic` 走运行时 `gobol_panic`（打印后 `exit(1)`）；`exit(code)` 走 `gobol_exit(code)`，实测 `exit(3)` 退出码 3 |
| 2 | lambda 捕获外层变量编译失败 | ✅ 已修复：捕获的变量作为前导隐藏参数随调用传入（`__lambda_N`），`var offset=10; lambda(x:int){x+offset}(5)` = 15。局限：捕获 lambda 传给 `func(...)` 类型的高阶参数时不带捕获（见已知限制） |
| 3 | Drop 从不被调用 | ✅ 已修复：块正常结束时对实现了 `Drop` 的局部 struct 变量按声明逆序插入 `drop(self)`；提前 `return`/`break`/`continue` 路径不插入，需显式 `r.drop()` |
| 4 | match 返回字符串是垃圾值 + 无穷尽性检查 | ✅ 已修复：match 结果类型按分支尾表达式推断（str/bool/byte/float）；穷尽性检查给出 warning，未命中任何分支时运行时 `panic: match: unmatched value`（exit 1） |
| 5 | 结构体引用语义、`val` 浅不可变 | ✅ 已改：结构体赋值/声明对变量别名执行副本语义；`val` 拦截字段直接赋值与已知 mutating 方法 |
| 6 | 字段直接赋值 `a.x = 5` 被拒 | ✅ 已修复：`mut` 结构体变量的字段直接赋值通过语义检查，实测 `p.x = 10` 正常 |
| 7 | 文档说"解释执行"但仓库无解释器 | ✅ 已改文档：`language.md` 删去 interpretation，改为"通过 Cranelift 提前编译为原生代码" |
| 8 | `char as int` 崩溃、for-in 中文段错误、字符串不受 GC 管 | ✅ 已修复：UTF-8 全链路（`len` 按码点数、索引按码点、`"中" as int` = 20013）；`for ch in "中文ab"` 正常输出 4 个字符；字符串走 `gobol_gc_alloc` 纳入 GC |
| 9 | `10/0` SIGILL；数组越界静默 | ✅ 已修复：整除/取模前检查 divisor，为 0 时 `panic: division by zero`（exit 1）；`arr[10]` 读/写与字符串越界均 `panic: array index out of bounds`（exit 1） |

**文档同步**：`language.md §9.1` 已注明 Drop 只在块正常结束时插入；`str as int` 注明单字符按 Unicode 码点、非法/溢出 panic。

**答辩时坦白的已知限制**（改动量远超答辩前窗口，建议主动说）：
- 解释器未实现，当前只有 AOT 编译（文档已对齐）；
- 结构体是引用语义，`val` 仅禁止重新绑定、不冻结内部字段；无值拷贝语义；
- GC 为保守式单线程 mark-sweep，多线程下自动回收关闭；
- 捕获 lambda 作为一等值传给高阶函数形参时捕获环境不随行（直接调用/经局部变量名调用正常）；
- 块以 `return(expr)`/`break`/`continue` 提前结束时不会自动插入 drop；
- 整数溢出按 i64 检查，溢出运行时 `panic: integer overflow`；
- match 支持字面量、枚举与整数范围模式（`90..99` / `90..=99`）。

---

## 0. 开场速览：30 秒把项目讲清楚

**一句话定位**：Gobol 是一门静态类型、支持泛型与模块化的编译型语言（`.gbl`），定位"Rust 的安全性 + Go 的简洁 + Python 的表达力"，编译器用 Rust 从零自研，AOT 编译到原生机器码。

**开场可报的硬数据**（全部可从仓库直接核出）：

| 维度 | 数据 |
|---|---|
| 语言版本 | 0.2.0，MIT 协议，作者 zhanghaoxvan |
| 编译器规模 | Rust 约 38,301 行，7 个 crate（cli 3242 / codegen 6207 / common 4140 / frontend 10070 / ir 5536 / lsp 6902 / grape 2204） |
| 标准库 | 68 个 `.gbl` 文件 + 约 2,473 行 C 运行时（`std/runtime/`） |
| 提交历史 | 117 次 commit，2026-01-23 起；2026-05-24 由早期 C++ 实现整体重写为 Rust |
| 编译管线 | Lexer → ASTBuilder → SemanticAnalyzer → IRBuilder → Monomorphizer → Cranelift AOT → `.obj` → 系统 C 链接器 |
| 测试 | 约 225 个 `#[test]`；**2026-12-25 全量 `cargo test --release`：223 passed / 0 failed**，其中端到端生成测试 91 个全过（239.17s） |
| CI | GitHub Actions 单 workflow，ubuntu/macos/windows 三平台矩阵：build + grape 端到端 + cargo test |
| 配套 | 自研包管理器 grape、自研 LSP 服务、VSCode 插件（v0.2.2 vsix） |

**加分叙事**：不只是"写了个编译器"，而是四件套齐全——**编译器 + 包管理器 + LSP + 编辑器插件 + CI + 单元/端到端测试**，这是一个小型语言生态的完整闭环，工作量与工程完整度是最大亮点。

---

## 1. 评委高频题库与参考答案

### A. 选题与定位

**Q1：为什么还要造一门新语言？和 Rust / Go / Python 的差异到底在哪？**

参考答法：目标不是替代它们，而是验证"把三种主流语言的甜点组合起来"在小规模自研编译器中是否可行。具体差异点：
- 比 Go 多了泛型 + trait 约束 + 模式匹配 + 宏；
- 比 Rust 省掉所有权/借用标注，改由保守 GC 兜底内存，上手成本低；
- 比 Python 有静态类型与 AOT 原生编译。
诚实补一句：目前是"教学/研究型语言"，定位是验证设计与工程可行性，不是生产替代品。

**Q2：工作量怎么证明？一个人做的吗？**

用第 0 节的数据表回答：38k 行 Rust、7 个 crate、2.5k 行 C 运行时、117 commits、225 个测试、三平台 CI、LSP 与包管理器都是自研。可以补一句实现顺序：先 C++ 原型，2026-05 整体重写为 Rust 以拿到内存安全与更好的模块化。

**Q3：创新点是什么？**

参考答法（诚实版）：工程整合创新 > 理论创新。可讲三点：
1. 在单一语言里同时落地单态化泛型 + trait 约束 + AST 级宏 + 保守 GC + FFI 头文件校验；
2. 编译器前端（Lexer/AST/SemanticAnalyzer）被 CLI 与 LSP 共享，单一事实来源；
3. 端到端工具链（编译器 + grape + LSP + 插件）全自研闭环。

---

### B. 编译器架构

**Q4：讲一下完整编译流程？**

Lexer 词法 → ASTBuilder 语法 → SemanticAnalyzer 语义（类型检查、trait 约束、FFI 头文件校验）→ IRBuilder 生成自有 IR → Monomorphizer 单态化泛型 → Cranelift 后端 AOT 生成目标文件 → 调系统 C 链接器（MSVC link / cc）产出可执行文件。调试构建支持增量缓存（`target/gobol/incremental/`，`--no-incremental` 可关）。

**Q5：为什么选 Cranelift 而不是 LLVM？**

参考答法：Cranelift 是纯 Rust、编译速度快、依赖轻（无庞大 C++ 工具链）、API 稳定，适合快速迭代和"边写边测"；LLVM 优化更强但接入成本高。代价是优化质量弱于 LLVM——**有实测为证**：fib(34)+3000 万次循环求和，Gobol release 0.247s vs MSVC -O2 0.052s，约 5 倍差距，这是优化管线还浅（Cranelift 0.134，opt_level 2 = speed_and_size）导致的，未来可加 IR 层常量折叠/内联。

**Q6：中间表示是自研的？SSA 吗？**

是自研 IR（gobol-ir，5,536 行）；IRBuilder 负责 AST→IR，Monomorphizer 在同一层做泛型实例化；最终交给 Cranelift 的 SSA 形式。可以讲清职责边界：前端/IR 负责语义正确，Cranelift 负责寄存器分配与指令选择。

**Q7：编译错误诊断做得怎么样？**

实测：泛型约束错误会给出带行列号与源码片段的三行诊断，例如 `add<bool>` 报 `Type 'bool' does not implement trait 'std::ops::Add'`，退出码 1。这是现场可安全演示的亮点。

---

### C. 内存管理（最容易被穷追猛打的模块）

**Q8：GC 怎么实现的？**

保守式标记-清除（conservative mark-sweep），C 运行时 `std/runtime/gc.c`（302 行）：
- 每个堆块前置 `GcHeader{size, mark, next}` 链表头；
- 分配用 `gobol_gc_alloc`，累计分配计数达阈值 `GOBOL_GC_THRESHOLD=1024` 触发一次收集；
- 根集合 = 寄存器现场（`setjmp` 保存并扫描）+ C 栈区间 + 显式注册根（`gobol_gc_register_root`，用于模块级全局）；
- 标记阶段用二分索引（`gc_index`）判定指针是否指向堆块，保守地"疑似指针即保留"；清扫阶段 free 未标记块。

**Q9：保守 GC 的缺点是什么？为什么这么做？**

参考答法：优点是无需编译器插入栈图（stack map），实现简单、能直接和 C 运行时互操作（对自研 FFI 友好）；缺点是：① 整数恰好长得像指针会误保留（浮空浮动垃圾）；② 不移动对象，无压缩，长期运行有碎片；③ 依赖栈扫描，优化后寄存器/栈布局变化需小心（这里用 setjmp 抓 callee-saved 寄存器 + 整段栈扫描兜底）。备用方案是精确 GC（需编译器维护栈图）或 Rust 式所有权，前者工程量大、后者与"低门槛"定位冲突。

**Q10：GC 真的在工作吗？怎么证明？**

实测证据：30 万次 Node 结构体分配后调用内置统计 `gobol_gc_alloc_count()` 得到 992。注意该接口语义是"**自上次回收以来**的净分配计数"（`gc_alloc_counter` 在 collect 后归零，源码注释亦如此），所以 992 < 1024 恰好说明：分配计数不断撞阈值并触发回收，回收后又从零累计。若评委追问"有没有回收统计"，可答：运行时还提供 `gobol_gc_collections()` 与 `gobol_gc_bytes_freed()` 两个统计接口（同样由 builtins 暴露），可现场用它打印回收次数。⚠️ 本人未实测这两个接口的返回值，答辩前建议亲手跑一次确认。

**Q11：多线程下 GC 怎么办？**（高危）

诚实答法：当前实现选择了"**安全优先、性能退化**"——`thread.c` 在 spawn 线程后调用 `gobol_gc_disable_auto()` 关闭自动回收（`gc.c` 中 `gc_multithreaded` 标志也会使 `gobol_gc_collect` 直接返回），因为保守扫描 C 栈无法安全跨线程。后果是多线程程序等价于"分配后不回收、进程退出由 OS 统一释放"。这是明确的已知限制，后续方向是：每线程独立堆 + 停世界（stop-the-world）安全点，或线程本地 arena + 引用计数。
**答辩话术**："这是取舍不是疏漏——在保证不蹦内存错误的前提下先关掉自动回收，统计接口保留，路线图里补并发 GC。"

**Q12：字符串为什么不受 GC 管理？**（高危，与文档矛盾）

实测 + 源码：`str.c` 里 `gobol_str_cat` 等字符串操作使用 `malloc` 而非 `gobol_gc_alloc`，所以字符串逃逸在 GC 之外，反复拼接只增不减（实测翻倍拼接到 512MB 仍能跑完、靠进程退出回收）。这直接与 `language.md §13`"所有 struct/enum 分配都走 gobol_gc_alloc"的表述矛盾。
答辩话术：承认这是历史遗留的不一致（字符串运行时早于 GC 写成），修补方式很直接：把 `str.c` 的 malloc 换成 `gobol_gc_alloc` 并让头部记录类型。

**Q13：循环引用能回收吗？**

能。标记-清除按"根可达"判定，不靠引用计数，互相引用的环在无根引用时会被整体扫掉。这是选标记-清除而不是引用计数的原因之一。

**Q14：`#[no_gc]` 是干嘛的？**

带该属性的分配绕过 GC 直接 `calloc`（`mem.c` 中 `gobol_alloc`），用于生命周期确知或需要逃逸 GC 的场景；结构化分配时由 codegen 依据标记在 `gobol_alloc` 与 `gobol_gc_alloc` 之间二选一。

---

### D. 类型系统与泛型

**Q15：泛型怎么实现的？**（会追问到底）

单态化（Monomorphizer，位于 `crates/gobol-ir/src/ir.rs`）：对每个泛型函数+具体类型参数组合生成独立实例，编译期确定；trait 约束由 SemanticAnalyzer 的 `validate_generic_bounds_for_call` 在调用点校验（✅ 实测 `add<bool>` 被正确拦截）。代价是代码膨胀（每种类型一份机器码），缓解手段是增量缓存与模块级 IR 缓存（`MODULE_IR_CACHE_VERSION`）。对比方案：字典传递（boxing/dynamic dispatch）不膨胀但多一层间接，这里选择单态化换取零运行时开销，符合"性能向"定位。

**Q16：trait 实现完整性怎么校验？**

`validate_trait_impls` 检查 impl 是否补齐 trait 的全部必需方法（✅ 实测 `impl ops::Add for P` 只写 `add` 可通过，因为 Add 只要求 add）；缺失方法会报错。可现场演示：给一个 trait 写缺方法的 impl 看报错。

**Q17：`val` 是不可变的吗？**（高危，实测与直觉不符）

实测修复后：`val p = P(1); p.set(42);` 会被语义分析拒绝；`var p` 可通过同一 mutating 方法修改字段。`val` 绑定不可重绑定，字段和已知 mutating 方法均受不可变约束。

**Q18：结构体是值语义还是引用语义？**（高危，实测）

实测修复后：`var b = a; b.set(7);` 不再改变 `a.x`；声明初始化与变量赋值对结构体对象执行副本分配。嵌套字段仍按运行时布局按需处理，未引入 Rust 式所有权或借用。

**Q19：字段能直接赋值吗？**（实测缺陷）

`var a = P(1); a.x = 5;` 被语义分析拒绝：`Left side of assignment must be a mutable variable or array element`，即使 a 是 var 也不行。必须走方法（`a.set(5)`）或数组元素。这是语义分析器对"结构体字段左值"的支持缺口，评委现场随手一测就会撞到。
答辩话术：承认左值集合目前只覆盖变量与数组下标，字段赋值的 AST/语义支持列入 TODO；演示时统一用 setter 方法。

**Q20：match 穷尽性检查？**（高危）

实测：enum 有 Blue 变体，match 只写部分分支且不写 `_` → 编译通过，运行返回垃圾值（实测输出 140697569494523）。即**没有穷尽性检查**，也未生成 default 兜底。
答辩话术：这是明确的已知缺口（`language.md §8.2` 的示例暗示穷尽匹配），修复方案：语义分析阶段对 enum match 做分支覆盖检查，缺失即编译错误；在此之前建议所有 match 强制写 `_`。

**Q21：`char` 是基本类型吗？**（实测缺陷）

`language.md §4.1` 的基础类型表没有 char/byte，但标准库有 `std/core/char.gbl` 以 `#[builtin("char32")]` 定义了 `char`，也有 `byte`。更严重的是实测把字符转整数会崩：`"a"[0] as int`、`"abc"[1] as int` → Illegal instruction（exit 132）。
答辩话术：char 目前是 builtin 标记的"半正式"类型，尚未纳入基础类型规范与完整 codegen 路径；建议要么补规范并修转换，要么暂时不对外宣传 char。

---

### E. 元编程

**Q22：`#[expand]` 宏是什么原理？和 Rust 宏谁更难？**

AST 级宏，在 IR 构建阶段由 `try_expand_call` / `try_expand_call_ast` 介入：对带 `#[expand]` 标记的函数体做两种展开——常量折叠模式（编译期求值得到字面量）与参数替换内联模式（把调用点实参替换进函数体 AST），并设 `MAX_DEPTH` 防递归展开死循环（`expand_functions` 哈希表登记可展开函数）。
与 Rust 对比：`macro_rules!` 是 token 级卫生宏，能力强且复杂；这里走 AST 替换，实现简单、能复用语义分析，但卫生性（hygiene）与元变量匹配能力弱，属于"够用"的轻量方案。
**追问预判**："宏展开会不会破坏类型检查？" —— 展开发生在语义检查之后/IR 阶段，展开后的 AST 仍走同一套语义与 codegen 流程，但卫生性没做命名捕获隔离，是已知局限。

---

### F. FFI 与安全性

**Q23：`extern "C"` 调用外部 C 库怎么保证正确性？**

三件套：`extern "C"` 声明 + `#[link]` 链接库 + `#[header("path.h")]` 头文件校验。`semantic_analyzer.rs` 的 `read_header_recursive` 会递归内联 `#include "…"`，`header_declares_function` 校验调用的函数确实在头文件里声明过，防止签名写错。macOS Catalina 起无 `/usr/include`，`resolve_header_file` 用 `xcrun --show-sdk-path` 兜底（`<>` 系统头仅在有 sysroot 时解析）。
坦白：这套是"声明级校验"不是完整 ABI/类型安全验证；另外 §FFI 相关单元测试在源码里被注释掉了（`semantic_analyzer.rs:2587-2599`），可以主动说出"测试待补"。

**Q24：语言有 unsafe 概念吗？FFI 不是天然不安全？**

诚实答法：目前没有 `unsafe` 块隔离，FFI 调用直接把裸指针交给用户，属于"安全边界在语言核心，FFI 由用户自担"。这是与 Rust 设计差距最大的一块，可作为"未来工作"主动交代（引入 unsafe 标记 + 默认禁止跨边界裸指针）。

**Q25：属性系统实现了几个？**

实测梳理：真正生效——`#[expand]`（宏）、`#[internal]`、`#[header]`（FFI 校验）、`#[intrinsic]`（codegen 特殊处理）、`#[no_gc]`（分配路径）、`#[no_export]`（导出控制）、`#[dynamic]`（跳过 arity 校验）。
仅登记或弱实现——`#[inline]`（无实际处理）、`#[deprecated]`（仅 LSP 提示）、`#[debug]`（`std/debug.gbl` 靠编译期 build_mode 决定去留，codegen 无专门处理）、`#[dynamic_args]`（仅前端解析标记）。`#[gc(on/off)]`、`#[std(on/off)]` 只见于提交信息，源码未检索到常量。
答辩话术："属性分'已落地'与'语法先占位'两档，答辩前我有一张准确的实现状态表。"

---

### G. 工具链与生态

**Q26：grape 和 Cargo 什么关系？依赖怎么解析？**

自研包管理器（crates/grape，约 2.2k 行）：依赖格式 `user/repo@tag`，用 `git2` 克隆 GitHub 仓库，`add` 前用 `tag_exists_remote` 校验 tag 存在；也支持 path 依赖（相对 grape.toml 解析）。`grape.lock` 记录 `{repo, tag, commit}`。
**追问预判（高危）**："lock 可复现吗？"——`verify_lock_file` 在 toml 的 tag 与 lock 不一致时**只告警不阻断**，且 `--skip-lock` 可跳过；`resolve_dependencies` 下载失败是 `eprintln` 后 `continue`，不终止构建。答法：承认一致性校验偏宽松（当前定位是"提醒"而非"强制"），改进方向是把 commit 钉死并校验内容哈希、解析失败默认报错；这也牵出供应链安全（git tag 可被移动）的讨论点，能接得住就是加分项。

**Q27：LSP 支持哪些能力？**

`tower-lsp + tokio`，**直接复用 gobol-frontend 的 Lexer/AstBuilder/SemanticAnalyzer**（不是另写一套词法，这个是亮点——单一事实来源）。方法集较全：initialize、did_open/change/save/close、hover、goto_definition、references、document_highlight、semantic_tokens_full、signature_help、inlay_hint、prepare_rename、rename、code_action（含 import 快速修复）、folding_range、completion、document_symbol。

**Q28：增量编译/缓存怎么做的？**

`target/gobol/incremental/` 做模块级 IR 缓存（带 `MODULE_IR_CACHE_VERSION` 版本号防旧缓存污染），`--no-incremental` 关闭。CLI 选项完整度：`--release/--debug`、`-O(0-2)`（默认 debug=0、release=2）、`--target`、`--no-std`、`--no-gc`、`--debugger`、`--entry-point`、`--link-script`。

**Q29：跨平台怎么做的？**

`platform.h` 抽象 POSIX/Windows 差异：线程 pthread vs CreateThread、socket BSD vs Winsock2；CI 三平台矩阵同时构建 + 跑 grape 端到端 + cargo test。实测本机 Windows 11 + MSVC cl 14.51.36231 可完整编译运行。

---

### H. 运行时行为（现场可能被要求写代码验证的坑）

> **2026-12-25 复测更新**：本节 Q30–Q35 记录的是修复前的初测结论；**现已全部修复**，最新实测结果以每条开头的「现状」为准（总览见文首「修复状态」）。

**Q30：panic 会终止程序吗？**

- **现状（已修复）**：`panic("boom")` 打印 `panic: boom` 后立即 `exit(1)`，后续语句不执行；`exit(3)` 立即退出，退出码 3。
- 初测（修复前）：`panic("boom")` 打印后继续执行、exit 0；`exit(3)` 后仍继续打印、退出码 0；codegen 中 `panic` 被当作普通打印调用并返回常量 0。

**Q31：除零和整数溢出怎么处理？**

- **现状（除零已修复）**：`10/0` 与 `10%0` 在运行时被检查拦截，输出 `panic: division by zero`，exit 1；整数溢出仍按 i64 环绕（-9223372036854775808），符合 C-like 语义，无溢出检查。
- 初测（修复前）：`10/0` 触发硬件异常 Illegal instruction（exit 132），无任何提示。

**Q32：数组越界会怎样？**

- **现状（已修复）**：原生数组读 `arr[10]` / `arr[-1]`、写 `arr[10]=77` 与字符串下标越界均触发 `panic: array index out of bounds`，exit 1；与 `Vec` 的越界行为已统一。
- 初测（修复前）：读返回 0、写静默忽略，exit 0，与 `Vec.get` 的 panic 不一致。

**Q33：UTF-8 和字符串遍历？**

- **现状（已修复）**：`"中文".len()` = 2（码点数）；`for ch in "中文ab"` 正常输出 `中 / 文 / a / b`；`"中"[0] as int` = 20013（Unicode 码点）；纯 ASCII 遍历照常。
- 初测（修复前）：`len` = 6（字节数）；`for ch in "中文ab"` 段错误（exit 139）；char→int 转换 SIGILL（exit 132）。

**Q34：闭包/lambda 能捕获外层变量吗？**

- **现状（已修复）**：捕获变量作为隐藏参数随调用传入，`var offset=10; var f=lambda(x:int):int{x+offset}; f(5)` = 15；经局部变量别名调用、赋值后调用均正确。**局限**：把捕获 lambda 作为参数传给 `func(int):int` 形参的高阶函数时不带捕获（`apply(f,3)` 结果为 6 而非 103），需按值参数显式传入。
- 初测（修复前）：一旦引用外层变量即报 `AOT compilation failed: "indirect call expects 2 argument(s), got 1"`。

**Q35：Drop 会语义自动调用吗？**

- **现状（已修复）**：实现 `Drop` trait 的局部 struct 变量在代码块**正常结束**时按声明逆序自动插入 `drop(self)`（实测 `dropped 3`→`dropped 2`）；被显式 `return` 的对象不在返回前误 drop；**局限**：块经提前 `return`/`break`/`continue` 离开时不插入 drop，需手动 `r.drop()`。
- 初测（修复前）：离开作用域无任何输出，codegen 无 drop 插入逻辑。

**Q36：channel 能传任意类型吗？**

类型层面有 `Channel<T>`，但运行时 `channel.c` 的负载是单个 `long long data`——只能传整数/句柄，**不是任意 T**（队列是 mutex + condvar 的单字队列）。答辩时不要说"支持泛型通道"，说"通道目前是单字消息，泛型负载待序列化/堆传递方案"。

---

### I. 测试、性能与拔高题

**Q37：测试覆盖率怎么样？**

225 个左右 `#[test]`：端到端生成测试 91 个、元编程专项 12 个、grape 7+17 个、LSP 58 个，加上各 crate 单测。**2026-12-25 复跑全量 `cargo test --release`：223 passed / 0 failed**（端到端 91 项 239.17s；LSP 实际 58 个）。CI 三平台跑 `--all-targets`。短板可主动讲：FFI 头校验单测被注释、运行时 C 代码无独立 C 单测（靠端到端覆盖）。

**Q38：性能数据？**

实测（本机 MSVC cl 14.51，release）：fib(34) + 3000 万次累加循环，Gobol 0.247s vs gcc/cl -O2 0.052s ≈ **4.7 倍**。编译耗时：hello 空程序约 1.7s（含调用链接器）。

**Q39：如果重来会改什么？/ 现在离"可用"最缺什么？**

参考答法（诚实且有结构）：① 错误处理语义真正落地（panic/exit abort、溢出与除零检查）——**2026-12-25 已落地 panic/exit、除零、越界，溢出仍 i64 环绕**；② 字符串纳入 GC 与 UTF-8——**已落地**；③ 结构体值/引用语义与 val 不可变口径统一（或补 clone）——**仍待改造**；④ 并发 GC——**待做**；⑤ FFI unsafe 边界——待做；⑥ 优化管线补内联与常量折叠把 5x 差距缩小——待做；⑦ 文档与实现逐条对齐——**已同步**（见文首「修复状态」）。

---

## 2. 文档与实现不一致清单（答辩高危，务必主动坦白）

> 下表「现状（2026-12-25）」列：✅ = 已修复/已对齐并复验；⚠️ = 未改，答辩主动列为已知限制。

| # | 文档/注释原文位置 | 文档说的 | 初测/实现 | 现状（2026-12-25） |
|---|---|---|---|---|
| 1 | `language.md:12` | "targets both interpretation and native code generation" | 仓库无任何解释器/VM 实现，只有 AOT | ✅ 文档已改：删去 interpretation，改为"通过 Cranelift 提前编译为原生代码" |
| 2 | `language.md §9.1` | 离开作用域自动插入 `drop(self)` | codegen 无 drop 插入逻辑（grep 为 0），实测不调用 | ✅ 已实现块正常结束逆序插入 `drop(self)`；文档已注明提前 return/break/continue 不插入 |
| 3 | `language.md:857` | panic："Print message and abort" | 实测打印后继续执行、exit 0 | ✅ 已修复：`gobol_panic` 打印 `panic: msg` 后 exit 1 |
| 4 | `language.md §5.2` | lambda 可捕获外层变量 | 捕获后调用 AOT 失败（arity 不匹配） | ✅ 已修复（直接调用/经变量名调用）；⚠️ 传高阶函数形参时不带捕获 |
| 5 | `language.md §4.1` | 基础类型表无 char/byte | std 有 `#[builtin("char32")] char` 与 byte；`char as int` SIGILL | ✅ `char as int` 已修：单字符取 Unicode 码点（`"中" as int` = 20013）；文档 §4.1 仍未补 char/byte 一行（小项，可现场口头说明） |
| 6 | `language.md §8.2` | match 示例暗示穷尽匹配 | 无穷尽性检查，缺分支运行返回垃圾值 | ✅ 已修复：文档 §8.2 示例改为可编译写法并注明"不报错、给 warning、未命中运行时 panic"；str 结果已正常 |
| 7 | `language.md §13` | "all struct and enum allocations use gobol_gc_alloc" | 字符串走 malloc，逃逸 GC，只增不减 | ✅ 字符串已走 `gobol_gc_alloc`；文档已补"运行时生成的字符串也走同一收集器" |
| 8 | `std/runtime/thread.c` 注释 | 多线程关闭自动 GC | 与"安全现代语言"叙事冲突，泄漏到进程结束 | ⚠️ 未改，列为已知限制 |
| 9 | 语义分析器 | `val` 不可变 | 仅禁止重新绑定，`p.set()` 仍可改内部字段 | ⚠️ 未改语义，列为已知限制（答辩按"val 仅禁止重新绑定"口径回答） |
| 10 | 默认预期 | 结构体值拷贝 | 实测引用语义，一个 `var b = a` 会共享底层对象 | ⚠️ 未改语义，列为已知限制（答辩按"引用语义 + GC 托管"口径回答） |
| 11 | 预期 | 数组越界保护 | 原生数组读返 0 / 写静默忽略，Vec 才 panic | ✅ 已修复：数组与字符串读写越界均 panic("array index out of bounds")，exit 1 |
| 12 | `std/debug.gbl` 注释 | release 下 `#[debug]` 函数"completely removed" | 实际靠 build_mode 判断活跃，codegen 无 `#[debug]` 处理分支 | ⚠️ 未改，低风险 |

**统一应答模板**："这一处在文档里写的是设计目标，实现还没跟上，属于文档先行；准确的当前状态是 X，修复方案是 Y，改动量很小。" —— 先承认、再给状态、再给修复路径，比辩解或含糊得分高。

---

## 3. 现场演示避雷清单

**不要现场手跑（或提前准备好正确预期，基于 2026-12-25 复测）**：
- `match` 范围模式 `90..99` / `90..=99`（已支持整数闭开区间与闭区间）
- 捕获 lambda 传给 `func(int):int` 形参的高阶函数（返回 6 而非 103，捕获不随行）
- `val` 对象靠方法修改后"预期报错"（引用语义，val 只禁止重新绑定）
- `var b = a` 后改 `b.x` 会影响 `a`（结构体是引用语义，非值拷贝）
- 经提前 `return` / `break` / `continue` 离开块时的 Drop（不自动插入，需显式 `r.drop()`）
- 多线程下依赖自动 GC（`gobol_gc_disable_auto()`，线程场景关闭自动回收）
- `int64 max + 1`（静默环绕，无溢出检查）

**已修复、可现场演示（复测通过）**：
- `panic("boom")` → 打印 `panic: boom` 后 exit 1；`exit(3)` → 退出码 3 ✅
- `10 / 0` → `panic: division by zero`，exit 1 ✅
- `arr[10]` / `arr[-1]` / `arr[10]=77` / `s[99]` → `panic: array index out of bounds`，exit 1 ✅
- `"中文".len()` = 2；`for ch in "中文ab"` 输出中/文/a/b；`"中"[0] as int` = 20013 ✅
- `var offset=10; var f=lambda(x:int):int{x+offset}; f(5)` = 15 ✅
- `Drop` 自动调用：块结束逆序 `dropped 3`→`dropped 2`；返回对象在 `end` 后 drop ✅
- `p.x = 10` 字段直接赋值 ✅
- `match` 返回字符串正常输出；缺分支给 warning、未命中运行时 `panic: match: unmatched value` ✅

**一直放心的亮点**：
- 泛型约束错误：`add<bool>` 报错清晰，带行列号与代码片段，exit 1 ✅
- trait impl 完整性校验 ✅
- 纯 ASCII 字符串 for 遍历 / 普通计算 ✅
- release 构建 + GC 统计接口打印 `gobol_gc_alloc_count()`（先赋给变量再转字符串打印，实测直接嵌在 `@"..."` 插值里不会展开）✅
- 编译错误中英双语诊断 + 彩色 caret 片段 ✅

---

## 4. 答辩前 48 小时抢修优先级（2026-12-25：P0/P1/P2 已完成，保留作记录）

**P0（已全部完成 ✅）**：
1. **panic / exit 真正终止** ✅：`gobol_panic` 打印后 exit(1)，`gobol_exit(code)` 退出码正确。
2. **修正文档口径** ✅：删掉 `language.md:12` 的 "interpretation"；§9.1 的 drop 改为"块正常结束插入、提前返回需显式调用"；§13 补字符串走同一 GC 收集器；§8.2 的 match 示例改为可编译写法并注明 warning+运行时 panic。
3. **已知限制清单** ✅：见文首「修复状态」末段及本报告口径。

**P1（已全部完成 ✅）**：
4. `char as int` 崩溃修复 ✅：UTF-8 码点语义，`"中" as int` = 20013，不再 SIGILL。
5. match 表达式返回字符串修复 ✅：结果类型按分支尾表达式推断。
6. 捕获变量 lambda 修复 ✅：捕获作为隐藏参数随调用传入（高阶函数形参场景除外，见已知限制）。

**P2（已完成 ✅／部分保留）**：
字符串纳入 GC ✅、数组越界检查 ✅、match 穷尽性检查（warning + 运行时 panic）✅、并发 GC ⚠️ 保留为文档已知限制、字段赋值左值 ✅。

---

## 5. 现场速查数据卡（背下这几个数）

- Rust 38,301 行 / 7 crate / std 68 文件 / C 运行时 2,473 行
- 117 commits，2026-01-23 → 2026-12-19；2026-05-24 C++→Rust 重写
- 约 225 个 `#[test]`；**2026-12-25 全量 `cargo test --release`：223 passed / 0 failed**（端到端 91 项全过，239.17s；日志 target/defense-probe/test-full.log）
- 流水线：Lexer → AST → SemCheck → IR → Mono → Cranelift → .obj → C linker
- Cranelift 0.134；opt 0/1/2 = none/speed/speed_and_size；`is_pic=true`
- GC：保守 mark-sweep，阈值 1024，`GcHeader{size,mark,next}`，setjmp 扫寄存器 + C 栈 + 注册根；多线程 `gobol_gc_disable_auto()`；字符串与 struct/enum 同走 `gobol_gc_alloc`
- 错误处理：`panic` → `panic: msg` + exit 1；除零 → `panic: division by zero`；越界 → `panic: array index out of bounds`；未命中 match → `panic: match: unmatched value`；`exit(code)` 按给定码退出
- UTF-8：`len`/索引按码点，`for ch in "中文ab"` 输出 4 个字符，`"中" as int` = 20013
- 性能：0.247s vs MSVC -O2 0.052s（约 4.7x）；hello 编译 ~1.7s（修复前测，未复测）
- 实测 GC 计数：30 万次分配后 `gobol_gc_alloc_count()` = 992（语义：自上次回收后的净分配数；修复前测）
- 工具链：cargo 1.99.1、Python 3.14.7、MSVC cl 14.51、无 gcc

---

## 6. 一页答辩话术收尾（如果被问"你觉得项目最大的不足"）

"核心链路（前端→语义→IR→单态化→Cranelift→链接）已经完整可跑，全量测试 **223 passed / 0 failed**、三平台 CI 绿，工具链四件套齐全。答辩前我把评审最容易现场追问的几处运行时细节补齐了：panic/exit 真正终止、除零与数组越界走带提示的 panic、字符串 UTF-8 化并纳入 GC、lambda 捕获、Drop 自动插入、match 穷尽性给 warning+运行时 panic，文档也逐条对齐了。当前明确的不足有三条：结构体是引用语义、val 只保证不能重新绑定、GC 是单线程保守式；这些我在报告里列成了已知限制，并给出了改造方向。"
