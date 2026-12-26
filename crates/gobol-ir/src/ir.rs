// ir.rs
use crate::ast::*;

use crate::environment::DataType;

use serde::{Deserialize, Serialize};

use std::collections::{HashMap, HashSet};

// ==================== IR 数据结构 ====================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GobolIR {
    pub functions: Vec<IRFunction>,
    pub structs: Vec<IRStruct>,
    pub impls: Vec<IRImpl>,
    pub main_function: Option<String>,
    /// Module-level mutable `var` declarations, shared storage across all
    /// functions. Each entry is (name, type, initializer).
    pub globals: Vec<(String, DataType, Option<IRExpr>)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IRFunction {
    pub name: String,
    pub generic_params: Vec<String>,
    pub generic_bounds: Vec<(String, Vec<String>)>,
    pub params: Vec<IRParam>,
    pub return_type: DataType,
    pub body: Option<IRBlock>,
    pub is_main: bool,
    pub is_method: bool,
    pub struct_name: Option<String>,
    /// Full attribute parameters survive the pipeline (custom attributes
    /// are queryable at runtime via gobol_attr_query).
    pub attributes: Vec<Attribute>,
    /// extern "C" variadic functions (declared with `...`) set this to true.
    pub is_variadic: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IRParam {
    pub name: String,
    pub ty: DataType,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IRStruct {
    pub name: String,
    pub generic_params: Vec<String>,
    pub fields: Vec<IRField>,
    /// Full attribute parameters (e.g. "no_gc", "internal", custom ones).
    pub attributes: Vec<Attribute>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IRField {
    pub name: String,
    pub ty: DataType,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IRImpl {
    pub struct_name: String,
    pub trait_name: Option<String>,
    pub generic_params: Vec<String>,
    pub methods: Vec<IRFunction>,
    pub attributes: Vec<Attribute>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IRBlock {
    pub statements: Vec<IRStmt>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IRStmt {
    DebugLocation(i32),
    Declaration {
        name: String,
        ty: DataType,
        init: Option<IRExpr>,
    },
    Expression(IRExpr),
    Return(Option<IRExpr>),
    If {
        cond: IRExpr,
        then_block: IRBlock,
        else_block: Option<IRBlock>,
    },
    While {
        cond: IRExpr,
        body: IRBlock,
    },
    Break,
    Continue,
    Assignment {
        target: IRExpr,
        value: IRExpr,
    },
    Call {
        func: String,
        args: Vec<IRExpr>,
        generic_args: Vec<DataType>,
    },
    MethodCall {
        object: Box<IRExpr>,
        method: String,
        args: Vec<IRExpr>,
        generic_args: Vec<DataType>,
    },
    For {
        vars: Vec<String>,
        iterable: IRExpr,
        body: IRBlock,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IRExpr {
    Literal(LitValue),
    Variable(String),
    Binary {
        op: String,
        left: Box<IRExpr>,
        right: Box<IRExpr>,
    },
    Unary {
        op: String,
        operand: Box<IRExpr>,
    },
    Call {
        func: String,
        args: Vec<IRExpr>,
        generic_args: Vec<DataType>,
    },
    MethodCall {
        object: Box<IRExpr>,
        method: String,
        args: Vec<IRExpr>,
        generic_args: Vec<DataType>,
    },
    MemberAccess {
        object: Box<IRExpr>,
        member: String,
    },
    ArrayIndex {
        array: Box<IRExpr>,
        index: Box<IRExpr>,
    },
    ArrayLiteral(Vec<IRExpr>),
    TupleLiteral(Vec<IRExpr>),
    StructLiteral {
        name: String,
        fields: Vec<(String, IRExpr)>,
    },
    Cast {
        expr: Box<IRExpr>,
        target: DataType,
    },
    Bitcast {
        expr: Box<IRExpr>,
        target: DataType,
    },
    Assignment {
        target: Box<IRExpr>,
        value: Box<IRExpr>,
    },
    /// Address of a named function (used to pass functions as arguments).
    FuncRef(String),
    /// Heap closure value: function name plus captured variable values.
    Closure {
        func: String,
        captures: Vec<(String, DataType)>,
    },
    /// Call a function through a pointer value (e.g. a `func(...)` parameter).
    IndirectCall {
        callee: Box<IRExpr>,
        args: Vec<IRExpr>,
    },
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LitValue {
    Int(i64),
    Byte(u8),
    Float(f64),
    Bool(bool),
    Str(String),
    None,
}

// ==================== IR 构建器 ====================

pub struct IRBuilder {
    // 输出
    ir: GobolIR,

    // 当前状态
    current_function: Option<String>,
    current_struct: Option<String>,
    current_function_return: DataType,
    current_ir_function: Option<IRFunction>,
    current_block: Vec<IRStmt>,
    expr_stack: Vec<IRExpr>,
    in_function: bool,
    in_impl: bool,
    block_depth: usize,

    // 泛型上下文
    generic_stack: Vec<HashMap<String, DataType>>,

    // 类型环境
    structs: HashMap<String, IRStruct>,
    methods: HashMap<String, Vec<IRFunction>>,

    // 错误收集
    errors: Vec<String>,

    /// 枚举变体索引: (enum_name, variant_name) -> variant_index
    variant_indices: HashMap<(String, String), i32>,
    /// 枚举变体 payload 类型和泛型参数，用于 match 解构时恢复字段类型。
    enum_payload_types: HashMap<(String, String), Vec<DataType>>,
    enum_generic_params: HashMap<String, Vec<String>>,

    // #[expand] functions: name → (param names, body IR)
    expand_functions: HashMap<String, (Vec<String>, IRBlock)>,
    // Current file path for file() macro in #[expand] context
    current_file: String,
    // Counter for generating unique temp variable names (e.g. __try_tmp_N)
    tmp_counter: usize,
    // Counter for generating unique anonymous lambda function names (__lambda_N)
    lambda_counter: usize,
    // Tracks local variable types in the current function scope so that
    // captured variables (free vars in lambdas) can be typed correctly.
    var_types: HashMap<String, DataType>,
    // Most recently compiled lambda: (anonymous fn name, captured var names).
    last_lambda: Option<(String, Vec<String>)>,
    // Local variable holding a lambda → (anonymous fn name, captured var names).
    // Used at indirect call sites to prepend captured values as leading args.
    lambda_captures: HashMap<String, (String, Vec<String>)>,
    // Struct types that define a `drop` method (impl Drop); locals of these
    // types get an automatic `drop()` call when their block ends normally.
    drop_types: HashSet<String>,
    // Locals declared in the current block scope: (name, type). Used to emit
    // automatic `drop()` calls at the end of the block.
    scope_locals: Vec<(String, DataType)>,
    // Module-level mutable `var` declarations collected during build().
    globals: Vec<(String, DataType, Option<IRExpr>)>,
    target: String,
}

impl IRBuilder {
    pub fn new() -> Self {
        IRBuilder {
            ir: GobolIR {
                functions: Vec::new(),
                structs: Vec::new(),
                impls: Vec::new(),
                main_function: None,
                globals: Vec::new(),
            },
            current_function: None,
            current_struct: None,
            current_function_return: DataType::None_,
            current_ir_function: None,
            current_block: Vec::new(),
            expr_stack: Vec::new(),
            in_function: false,
            in_impl: false,
            block_depth: 0,
            generic_stack: Vec::new(),
            structs: HashMap::new(),
            methods: HashMap::new(),
            errors: Vec::new(),
            variant_indices: HashMap::new(),
            enum_payload_types: HashMap::new(),
            enum_generic_params: HashMap::new(),
            expand_functions: HashMap::new(),
            current_file: String::new(),
            tmp_counter: 0,
            lambda_counter: 0,
            var_types: HashMap::new(),
            last_lambda: None,
            lambda_captures: HashMap::new(),
            drop_types: HashSet::new(),
            scope_locals: Vec::new(),
            globals: Vec::new(),
            target: String::new(),
        }
    }

    pub fn set_target(&mut self, target: impl Into<String>) {
        self.target = target.into();
    }

    fn platform_matches(&self, attrs: &[Attribute]) -> bool {
        let platforms: Vec<&str> = attrs
            .iter()
            .filter(|a| a.name == "platform")
            .flat_map(|a| a.values.iter().map(String::as_str))
            .collect();
        if platforms.is_empty() {
            return true;
        }
        let target = self.target.to_ascii_lowercase();
        let unix = target.contains("linux")
            || target.contains("darwin")
            || target.contains("bsd")
            || target.contains("solaris");
        platforms
            .iter()
            .any(|p| match p.to_ascii_lowercase().as_str() {
                "windows" => target.contains("windows"),
                "macos" => target.contains("darwin") || target.contains("macos"),
                "unix" | "posix" => unix,
                other => target.contains(other),
            })
    }

    /// Set the current source file path for `file()` macro in #[expand] context.
    pub fn set_current_file(&mut self, file: impl Into<String>) {
        self.current_file = file.into();
    }

    pub fn build(mut self, program: &Program) -> Result<GobolIR, Vec<String>> {
        // 第一遍：收集结构体与枚举定义，确保函数体中的类型布局、
        // 枚举变体构造函数和 match 标签都可解析。
        for stmt in program.get_statements() {
            if stmt.as_any().downcast_ref::<StructDefinition>().is_some()
                || stmt.as_any().downcast_ref::<EnumDefinition>().is_some()
            {
                stmt.accept(&mut self);
            }
        }

        // 第二遍：收集 impl 块
        for stmt in program.get_statements() {
            if stmt.as_any().downcast_ref::<ImplBlock>().is_some() {
                stmt.accept(&mut self);
            }
        }

        // 第三遍：收集函数
        for stmt in program.get_statements() {
            if stmt.as_any().downcast_ref::<Function>().is_some() {
                stmt.accept(&mut self);
            }
        }

        // 第四遍：收集 extern 块
        for stmt in program.get_statements() {
            if let Some(extern_block) = stmt.as_any().downcast_ref::<ExternBlock>() {
                if !self.platform_matches(extern_block.get_attributes()) {
                    continue;
                }
                for func in extern_block.get_functions() {
                    let name = func.get_name().to_string();

                    let params: Vec<IRParam> = func
                        .get_params()
                        .iter()
                        .map(|p| {
                            let pname = p.get_name().to_string();
                            let ty = self.ast_type_to_data_type(p.get_type());
                            IRParam { name: pname, ty }
                        })
                        .collect();

                    let return_type = self.ast_type_to_data_type(func.get_return_type());

                    self.ir.functions.push(IRFunction {
                        name: name.clone(),
                        generic_params: Vec::new(),
                        generic_bounds: Vec::new(),
                        params,
                        return_type,
                        body: None,
                        is_main: false,
                        is_method: false,
                        struct_name: None,
                        attributes: vec![Attribute::new("extern")],
                        is_variadic: func.is_variadic(),
                    });
                }
            }
        }

        // 第五遍：收集模块级可变全局变量（`var`）。这些是跨函数共享的
        // 存储，与函数局部变量不同。`visit_declaration` 在非函数上下文里
        // 会把它们记录到 self.globals。
        {
            let decls: Vec<&Box<dyn Statement>> = program
                .get_statements()
                .iter()
                .filter(|stmt| stmt.as_any().downcast_ref::<Declaration>().is_some())
                .collect();
            for stmt in decls {
                stmt.accept(&mut self);
            }
        }

        self.ir.globals = std::mem::take(&mut self.globals);

        if !self.errors.is_empty() {
            return Err(self.errors);
        }

        Ok(self.ir)
    }

    // ==================== 辅助方法 ====================

    fn push_expr(&mut self, expr: IRExpr) {
        self.expr_stack.push(expr);
    }

    fn pop_expr(&mut self) -> IRExpr {
        self.expr_stack.pop().unwrap_or(IRExpr::None)
    }

    /// Maps an operator string to its trait method name.
    /// Returns None for operators that should stay as Binary (logical, bitwise, etc.)
    fn operator_to_method(op: &str) -> Option<&str> {
        match op {
            "+" => Some("add"),
            "-" => Some("sub"),
            "*" => Some("mul"),
            "/" => Some("div"),
            "%" => Some("rem"),
            "==" => Some("eq"),
            "!=" => Some("ne"),
            "<" => Some("lt"),
            ">" => Some("gt"),
            "<=" => Some("le"),
            ">=" => Some("ge"),
            _ => None, // &&, ||, &, |, ^ stay as Binary
        }
    }

    fn push_generic_scope(&mut self, params: &[String]) {
        let mut bindings = HashMap::new();
        for p in params {
            bindings.insert(p.clone(), DataType::Struct(p.clone()));
        }
        self.generic_stack.push(bindings);
    }

    fn pop_generic_scope(&mut self) {
        self.generic_stack.pop();
    }

    fn lookup_generic(&self, name: &str) -> Option<DataType> {
        for scope in self.generic_stack.iter().rev() {
            if let Some(ty) = scope.get(name) {
                return Some(ty.clone());
            }
        }
        None
    }

    fn ast_type_to_data_type(&mut self, ty: Option<&dyn Type>) -> DataType {
        let ty = match ty {
            Some(t) => t,
            None => return DataType::None_,
        };

        // 检查是否是泛型参数
        let name = ty.get_name();

        // Pointer type
        if let Some(ptr) = ty.as_type_any().downcast_ref::<PointerType>() {
            let inner = self.ast_type_to_data_type(Some(ptr.get_pointee()));
            return DataType::Pointer(Box::new(inner));
        }
        if let Some(reference) = ty.as_type_any().downcast_ref::<ReferenceType>() {
            let inner = self.ast_type_to_data_type(Some(reference.get_referent()));
            return DataType::Reference(Box::new(inner));
        }
        // 检查数组类型 → return Array with element type
        if let Some(arr) = ty.as_type_any().downcast_ref::<ArrayType>() {
            let elem = self.ast_type_to_data_type(Some(arr.get_element_type()));
            return DataType::Array(Box::new(elem));
        }

        // Preserve callback signatures through IR so indirect calls use the
        // same parameter and return types as direct calls.
        if let Some(function) = ty.as_type_any().downcast_ref::<FunctionType>() {
            let parameters = function
                .get_param_types()
                .into_iter()
                .map(|parameter| self.ast_type_to_data_type(Some(parameter)))
                .collect();
            let return_type = function
                .get_return_type()
                .map(|return_type| self.ast_type_to_data_type(Some(return_type)))
                .unwrap_or(DataType::None_);
            return DataType::Function {
                parameters,
                return_type: Box::new(return_type),
            };
        }

        // 检查泛型类型（如 vec<int>）
        if let Some(gt) = ty.as_type_any().downcast_ref::<GenericType>() {
            let base_name = gt.get_base_name();
            // 如果是 vec，当作数组
            if base_name == "vec" && !gt.get_type_args().is_empty() {
                let elem = self.ast_type_to_data_type(Some(&*gt.get_type_args()[0]));
                return elem;
            }
            if base_name == "tuple" {
                return DataType::Tuple(
                    gt.get_type_args()
                        .iter()
                        .map(|ty| self.ast_type_to_data_type(Some(ty.as_ref())))
                        .collect(),
                );
            }
            let type_args = gt
                .get_type_args()
                .iter()
                .map(|arg| self.ast_type_to_data_type(Some(arg.as_ref())).to_string())
                .collect::<Vec<_>>();
            return DataType::Struct(format!("{}<{}>", base_name, type_args.join(", ")));
        }

        // 检查可空类型
        if let Some(nullable) = ty.as_type_any().downcast_ref::<NullableType>() {
            let inner = self.ast_type_to_data_type(Some(nullable.get_inner_type()));
            return DataType::Nullable(Box::new(inner));
        }

        if let Some(binding) = self.lookup_generic(name) {
            return binding;
        }

        // 基本类型
        match name {
            "int" => DataType::Int,
            "float" => DataType::Float,
            "bool" => DataType::Bool,
            "str" => DataType::Str,
            "none" => DataType::None_,
            // byte and unit aliases
            "byte" => DataType::Int,
            "()" => DataType::None_,
            name => DataType::Struct(name.to_string()),
        }
    }

    fn extract_generic_params(&self, func: &Function) -> Vec<String> {
        // Authoritative source: the explicit generic parameter list written in
        // the source, e.g. `<T, U>` in `func identity<T>(x: T): T`. This makes
        // single-uppercase names (the convention used throughout stdlib and
        // language.md) work, which the type-scanning fallback below alone would
        // miss (it only recognised lowercase identifiers).
        let mut params: Vec<String> = func.get_generic_params().clone();
        params.dedup();

        // Fallback: scan parameter / return types for generic-looking names so
        // legacy lowercase-style generics (written without an explicit <...>
        // list) keep working.
        if let Some(param_list) = func.get_parameters() {
            for p in param_list {
                self.collect_generic_names(p.get_type(), &mut params);
            }
        }

        if let Some(ret) = func.get_return_type() {
            self.collect_generic_names(Some(ret), &mut params);
        }

        params.dedup();
        params
    }

    fn collect_generic_names(&self, ty: Option<&dyn Type>, params: &mut Vec<String>) {
        let ty = match ty {
            Some(t) => t,
            None => return,
        };

        let name = ty.get_name();
        if let Some(function) = ty.as_type_any().downcast_ref::<FunctionType>() {
            for parameter in function.get_param_types() {
                self.collect_generic_names(Some(parameter), params);
            }
            if let Some(return_type) = function.get_return_type() {
                self.collect_generic_names(Some(return_type), params);
            }
            return;
        }

        // Only treat as generic param if lowercase AND not a built-in type
        let is_builtin = matches!(name, "int" | "float" | "bool" | "str" | "none");
        if !is_builtin && name.chars().next().is_some_and(|c| c.is_lowercase()) {
            params.push(name.to_string());
        }

        // 检查嵌套类型
        if let Some(gt) = ty.as_type_any().downcast_ref::<GenericType>() {
            for arg in gt.get_type_args() {
                self.collect_generic_names(Some(arg.as_type()), params);
            }
        }

        if let Some(arr) = ty.as_type_any().downcast_ref::<ArrayType>() {
            self.collect_generic_names(Some(arr.get_element_type()), params);
        }

        if let Some(nullable) = ty.as_type_any().downcast_ref::<NullableType>() {
            self.collect_generic_names(Some(nullable.get_inner_type()), params);
        }
    }

    fn finish_function(&mut self) {
        if let Some(mut func) = self.current_ir_function.take() {
            // Bodyless declarations (e.g. `#[intrinsic(...)] func foo(...);`)
            // keep body = None so the backend knows to dispatch them to the
            // C runtime instead of compiling a (non-existent) body.
            if Self::has_attr(&func.attributes, "intrinsic") && self.current_block.is_empty() {
                func.body = None;
                std::mem::take(&mut self.current_block);
            } else {
                func.body = Some(IRBlock {
                    statements: std::mem::take(&mut self.current_block),
                });
            }
            if func.is_main {
                self.ir.main_function = Some(func.name.clone());
            }
            self.ir.functions.push(func);
        }
        self.in_function = false;
        self.current_function = None;
        self.current_function_return = DataType::None_;
    }

    #[allow(dead_code)]
    fn visit_match_expression(&mut self, node: &MatchExpression) {
        // 1. Evaluate scrutinee
        let scrutinee = if let Some(scrut) = node.get_scrutinee() {
            scrut.accept(self);
            self.pop_expr()
        } else {
            IRExpr::None
        };

        let arms = node.get_arms();
        if arms.is_empty() {
            self.push_expr(IRExpr::None);
            return;
        }

        // 2. Create temp variable for match result
        let scrutinee_name = format!("__match_value_{}", self.tmp_counter);
        self.tmp_counter += 1;
        self.current_block.push(IRStmt::Declaration {
            name: scrutinee_name.clone(),
            ty: DataType::Int,
            init: Some(scrutinee.clone()),
        });
        self.var_types.insert(scrutinee_name.clone(), DataType::Int);
        let scrutinee = IRExpr::Variable(scrutinee_name);
        let tmp_name = format!("__match_result_{}", self.tmp_counter);
        self.tmp_counter += 1;

        // Determine result type from the arms
        let result_type = DataType::Str;

        // Initialize temp variable with default value
        self.current_block.push(IRStmt::Declaration {
            name: tmp_name.clone(),
            ty: result_type.clone(),
            init: Some(IRExpr::Literal(LitValue::Str("".to_string()))),
        });
        self.var_types.insert(tmp_name.clone(), result_type.clone());

        // 3. Build if-else chain (iterating arms from back to front)
        let mut else_block = None;

        for arm in arms.iter().rev() {
            // Build condition
            let cond = self.build_match_condition(&scrutinee, &arm.pattern);

            // Build arm body with assignment to temp variable
            let mut then_block = IRBlock {
                statements: Vec::new(),
            };

            if let Some(body) = &arm.body {
                let mut sub_builder = IRBuilder::new();
                sub_builder.generic_stack = self.generic_stack.clone();
                sub_builder.structs = self.structs.clone();
                sub_builder.variant_indices = self.variant_indices.clone();
                sub_builder.enum_payload_types = self.enum_payload_types.clone();
                sub_builder.enum_generic_params = self.enum_generic_params.clone();
                sub_builder.var_types = self.var_types.clone();
                sub_builder.drop_types = self.drop_types.clone();
                sub_builder.block_depth = 2;

                // ---- 新增：处理枚举变体模式中的变量绑定 ----
                if let MatchPattern::EnumVariant { payloads, .. } = &arm.pattern {
                    for payload in payloads {
                        if let MatchPattern::Variable(bind_name) = payload {
                            sub_builder
                                .var_types
                                .insert(bind_name.clone(), DataType::Int);
                        }
                    }
                }

                if let Some(block_node) = body.as_any().downcast_ref::<Block>() {
                    for stmt in block_node.get_statements() {
                        stmt.accept(&mut sub_builder);
                    }
                } else {
                    body.accept(&mut sub_builder);
                }

                // Extract the result value from the last statement
                if let Some(last_stmt) = sub_builder.current_block.last_mut() {
                    match last_stmt {
                        IRStmt::Expression(expr) => {
                            *last_stmt = IRStmt::Assignment {
                                target: IRExpr::Variable(tmp_name.clone()),
                                value: expr.clone(),
                            };
                        }
                        IRStmt::Return(Some(expr)) => {
                            *last_stmt = IRStmt::Assignment {
                                target: IRExpr::Variable(tmp_name.clone()),
                                value: expr.clone(),
                            };
                        }
                        _ => {}
                    }
                }

                then_block.statements.extend(sub_builder.current_block);
            }

            // Create if statement
            let if_stmt = IRStmt::If {
                cond,
                then_block,
                else_block: else_block.take(),
            };

            let mut block = IRBlock {
                statements: Vec::new(),
            };
            block.statements.push(if_stmt);
            else_block = Some(block);
        }

        // 4. Insert the if-else chain
        if let Some(final_block) = else_block {
            self.current_block.extend(final_block.statements);
        }

        // 5. Generate a Return statement so the sub-builder logic can extract the result
        self.current_block
            .push(IRStmt::Return(Some(IRExpr::Variable(tmp_name))));
    }

    #[allow(dead_code)]
    fn build_arm_body(&mut self, arm: &MatchArm) -> IRBlock {
        let mut block = IRBlock {
            statements: Vec::new(),
        };

        // 如果是变量模式，在 body 中声明变量
        if let MatchPattern::Variable(name) = &arm.pattern {
            // 这里需要从 scrutinee 推导类型，暂时用 Unknown
            block.statements.push(IRStmt::Declaration {
                name: name.clone(),
                ty: DataType::Unknown,
                init: Some(self.pop_expr()), // 这里需要保留 scrutinee
            });
            // 实际上我们应该把 scrutinee 推回栈，因为上面已经 pop 了
            // 更好的方式是在构建条件时不消耗 scrutinee
        }

        // 处理 body
        if let Some(body) = &arm.body {
            // 使用子构建器处理 body
            let mut sub_builder = IRBuilder::new();
            sub_builder.generic_stack = self.generic_stack.clone();
            sub_builder.structs = self.structs.clone();
            sub_builder.variant_indices = self.variant_indices.clone();
            sub_builder.enum_payload_types = self.enum_payload_types.clone();
            sub_builder.enum_generic_params = self.enum_generic_params.clone();
            sub_builder.var_types = self.var_types.clone();
            sub_builder.drop_types = self.drop_types.clone();
            // Set block_depth > 1 so tail expressions don't generate Returns,
            // but instead leave values on the expression stack for the parent context
            sub_builder.block_depth = 2;

            if let Some(block_node) = body.as_any().downcast_ref::<Block>() {
                for stmt in block_node.get_statements() {
                    stmt.accept(&mut sub_builder);
                }
            } else {
                body.accept(&mut sub_builder);
            }

            // Extract the last expression value if a tail expression was processed
            let last_val = sub_builder.pop_expr();
            block.statements.extend(sub_builder.current_block);
            // Push the value as an expression statement so it gets captured
            if !matches!(last_val, IRExpr::None) {
                block.statements.push(IRStmt::Expression(last_val));
            }
        }

        block
    }

    fn build_match_condition(&mut self, scrutinee: &IRExpr, pattern: &MatchPattern) -> IRExpr {
        match pattern {
            MatchPattern::Wildcard => IRExpr::Literal(LitValue::Bool(true)),
            MatchPattern::Literal(lit) => {
                let lit_expr = match lit {
                    RtValueSimple::Int(n) => IRExpr::Literal(LitValue::Int(*n)),
                    RtValueSimple::FloatStr(s) => {
                        if let Ok(f) = s.parse::<f64>() {
                            IRExpr::Literal(LitValue::Float(f))
                        } else {
                            IRExpr::Literal(LitValue::Str(s.clone()))
                        }
                    }
                    RtValueSimple::Str(s) => IRExpr::Literal(LitValue::Str(s.clone())),
                    RtValueSimple::Bool(b) => IRExpr::Literal(LitValue::Bool(*b)),
                };

                IRExpr::Binary {
                    op: "==".to_string(),
                    left: Box::new(scrutinee.clone()),
                    right: Box::new(lit_expr),
                }
            }
            MatchPattern::Variable(_name) => IRExpr::Literal(LitValue::Bool(true)),
            MatchPattern::Range {
                start,
                end,
                inclusive,
            } => {
                // `a..b`  → scrutinee >= a && scrutinee < b
                // `a..=b` → scrutinee >= a && scrutinee <= b
                let ge = IRExpr::Binary {
                    op: ">=".to_string(),
                    left: Box::new(scrutinee.clone()),
                    right: Box::new(IRExpr::Literal(LitValue::Int(*start))),
                };
                let upper = IRExpr::Binary {
                    op: if *inclusive { "<=" } else { "<" }.to_string(),
                    left: Box::new(scrutinee.clone()),
                    right: Box::new(IRExpr::Literal(LitValue::Int(*end))),
                };
                IRExpr::Binary {
                    op: "&&".to_string(),
                    left: Box::new(ge),
                    right: Box::new(upper),
                }
            }
            MatchPattern::EnumVariant {
                enum_name,
                variant_name,
                variant_index,
                ..
            } => {
                // 如果 variant_index 是 0（占位），从 variant_indices 中查找
                let idx = if *variant_index == 0 {
                    if let Some(&idx) = self
                        .variant_indices
                        .get(&(enum_name.clone(), variant_name.clone()))
                    {
                        idx
                    } else if let [idx] = self
                        .variant_indices
                        .iter()
                        .filter(|((_, name), _)| name == variant_name)
                        .map(|(_, index)| *index)
                        .collect::<Vec<_>>()
                        .as_slice()
                    {
                        *idx
                    } else {
                        // Patterns parsed without a resolvable enum path still
                        // retain the conventional standard-library variant
                        // names.
                        match variant_name.as_str() {
                            "Err" | "None" => 1,
                            _ => 0,
                        }
                    }
                } else {
                    *variant_index
                };

                IRExpr::Binary {
                    op: "==".to_string(),
                    left: Box::new(IRExpr::MemberAccess {
                        object: Box::new(scrutinee.clone()),
                        member: "_tag".to_string(),
                    }),
                    right: Box::new(IRExpr::Literal(LitValue::Int(idx as i64))),
                }
            }
        }
    }

    #[allow(dead_code)]
    fn error(&mut self, msg: &str) {
        self.errors.push(msg.to_string());
    }

    /// Try to evaluate an `#[expand]` function call at compile time.
    /// Returns `Some(LitValue)` if all arguments are literals and the
    /// function body can be evaluated; returns `None` to fall back to
    /// a runtime call.
    fn try_expand_call(&self, func_name: &str, args: &[IRExpr]) -> Option<LitValue> {
        let (param_names, body) = self.expand_functions.get(func_name)?;

        // All arguments must be literals for compile-time evaluation.
        let mut bindings: HashMap<String, LitValue> = HashMap::new();
        for (i, param_name) in param_names.iter().enumerate() {
            if i >= args.len() {
                return None;
            }
            match &args[i] {
                IRExpr::Literal(lit) => {
                    bindings.insert(param_name.clone(), lit.clone());
                }
                _ => return None, // Non-literal argument: fall back to runtime
            }
        }

        self.eval_ir_block(body, &mut bindings)
    }

    /// AST-level `#[expand]` macro expansion: substitute the call arguments
    /// (which may be arbitrary expressions, not just literals) directly into
    /// the macro body's result expression, returning the substituted
    /// `IRExpr`. This is the "macro_rules!"-style expansion — the call site
    /// is replaced by the macro body with parameters bound to the argument
    /// expressions.
    ///
    /// Example: `#[expand] func add(a, b) { a + b }` called as `add(x, y+1)`
    /// expands to `(x) + (y + 1)` (as an IR tree — precedence is preserved
    /// structurally because each operand is its own sub-tree).
    ///
    /// Falls back to the existing literal constant-folding path (which
    /// produces a single `IRExpr::Literal`) when all arguments are literals,
    /// so `square(7)` still folds to `49` at compile time.
    fn try_expand_call_ast(&self, name: &str, args: &[IRExpr]) -> Option<IRExpr> {
        const MAX_DEPTH: usize = 32;
        self.try_expand_call_ast_depth(name, args, 0, MAX_DEPTH)
    }

    fn try_expand_call_ast_depth(
        &self,
        name: &str,
        args: &[IRExpr],
        depth: usize,
        max_depth: usize,
    ) -> Option<IRExpr> {
        if depth >= max_depth {
            return None; // recursion guard
        }
        let (params, body) = self.expand_functions.get(name)?;
        if params.len() != args.len() {
            return None;
        }
        // The result expression is the body's `return expr;`, or — when there
        // is no explicit return — the trailing expression statement (the
        // implicit return). `return expr;` is converted to `expr` per the
        // design decision in the prompt.
        let result_expr = self.expand_result_expr(body)?;
        // Bind parameter names to the call argument expressions, then walk
        // the result tree replacing each `Variable(param)` with its argument.
        let env: HashMap<&str, &IRExpr> = params
            .iter()
            .zip(args.iter())
            .map(|(p, a)| (p.as_str(), a))
            .collect();
        let mut expanded = self.subst_expr(&result_expr, &env);
        // Recursively expand any `#[expand]` macro calls that appeared inside
        // the body (递归展开).
        expanded = self.expand_nested_macros(&mut expanded, depth + 1, max_depth);
        Some(expanded)
    }

    /// Extract the result expression of a macro body: the operand of the
    /// first `return expr;`, or the trailing `Expression` statement when the
    /// body uses an implicit return.
    fn expand_result_expr(&self, block: &IRBlock) -> Option<IRExpr> {
        // Explicit `return expr;` wins.
        for stmt in &block.statements {
            if let IRStmt::Return(Some(e)) = stmt {
                return Some(e.clone());
            }
        }
        // Otherwise the last bare expression statement is the implicit return.
        let mut last: Option<IRExpr> = None;
        for stmt in &block.statements {
            if let IRStmt::Expression(e) = stmt {
                last = Some(e.clone());
            }
        }
        last
    }

    /// Substitute `Variable(name)` nodes inside `expr` with the bound
    /// argument expressions from `env`. Other expression forms are
    /// reconstructed recursively, preserving their tree shape so operator
    /// precedence is encoded structurally (no re-parenthesization needed).
    fn subst_expr(&self, expr: &IRExpr, env: &HashMap<&str, &IRExpr>) -> IRExpr {
        match expr {
            IRExpr::Variable(name) => env
                .get(name.as_str())
                .map(|e| (**e).clone())
                .unwrap_or_else(|| expr.clone()),
            IRExpr::Binary { op, left, right } => IRExpr::Binary {
                op: op.clone(),
                left: Box::new(self.subst_expr(left, env)),
                right: Box::new(self.subst_expr(right, env)),
            },
            IRExpr::Unary { op, operand } => IRExpr::Unary {
                op: op.clone(),
                operand: Box::new(self.subst_expr(operand, env)),
            },
            IRExpr::Call {
                func,
                args,
                generic_args,
            } => IRExpr::Call {
                func: func.clone(),
                args: args.iter().map(|a| self.subst_expr(a, env)).collect(),
                generic_args: generic_args.clone(),
            },
            IRExpr::MethodCall {
                object,
                method,
                args,
                generic_args,
            } => IRExpr::MethodCall {
                object: Box::new(self.subst_expr(object, env)),
                method: method.clone(),
                args: args.iter().map(|a| self.subst_expr(a, env)).collect(),
                generic_args: generic_args.clone(),
            },
            IRExpr::MemberAccess { object, member } => IRExpr::MemberAccess {
                object: Box::new(self.subst_expr(object, env)),
                member: member.clone(),
            },
            IRExpr::ArrayIndex { array, index } => IRExpr::ArrayIndex {
                array: Box::new(self.subst_expr(array, env)),
                index: Box::new(self.subst_expr(index, env)),
            },
            IRExpr::ArrayLiteral(elems) => {
                IRExpr::ArrayLiteral(elems.iter().map(|a| self.subst_expr(a, env)).collect())
            }
            IRExpr::TupleLiteral(elems) => {
                IRExpr::TupleLiteral(elems.iter().map(|a| self.subst_expr(a, env)).collect())
            }
            IRExpr::StructLiteral { name, fields } => IRExpr::StructLiteral {
                name: name.clone(),
                fields: fields
                    .iter()
                    .map(|(n, e)| (n.clone(), self.subst_expr(e, env)))
                    .collect(),
            },
            IRExpr::Cast { expr, target } => IRExpr::Cast {
                expr: Box::new(self.subst_expr(expr, env)),
                target: target.clone(),
            },
            IRExpr::Bitcast { expr, target } => IRExpr::Bitcast {
                expr: Box::new(self.subst_expr(expr, env)),
                target: target.clone(),
            },
            IRExpr::Assignment { target, value } => IRExpr::Assignment {
                target: Box::new(self.subst_expr(target, env)),
                value: Box::new(self.subst_expr(value, env)),
            },
            IRExpr::IndirectCall { callee, args } => IRExpr::IndirectCall {
                callee: Box::new(self.subst_expr(callee, env)),
                args: args.iter().map(|a| self.subst_expr(a, env)).collect(),
            },
            // Leaves: literals, function refs, None — copied as-is.
            _ => expr.clone(),
        }
    }

    /// Walk `expr` and expand any call to a known `#[expand]` macro, so a
    /// macro body that calls another macro is fully inlined (递归展开). This
    /// runs after parameter substitution so nested calls have their argument
    /// expressions already in place.
    fn expand_nested_macros(&self, expr: &mut IRExpr, depth: usize, max_depth: usize) -> IRExpr {
        if depth >= max_depth {
            return expr.clone();
        }
        match expr {
            IRExpr::Call {
                func,
                args,
                generic_args,
            } => {
                // First recurse into the arguments.
                let new_args: Vec<IRExpr> = args
                    .iter()
                    .map(|a| {
                        let mut a = a.clone();
                        self.expand_nested_macros(&mut a, depth, max_depth)
                    })
                    .collect();
                // Then, if this call targets an #[expand] macro, expand it.
                if let Some(expanded) =
                    self.try_expand_call_ast_depth(func, &new_args, depth, max_depth)
                {
                    let mut e = expanded;
                    return self.expand_nested_macros(&mut e, depth, max_depth);
                }
                IRExpr::Call {
                    func: func.clone(),
                    args: new_args,
                    generic_args: generic_args.clone(),
                }
            }
            IRExpr::Binary { op, left, right } => {
                let l = self.expand_nested_macros(left, depth, max_depth);
                let r = self.expand_nested_macros(right, depth, max_depth);
                IRExpr::Binary {
                    op: op.clone(),
                    left: Box::new(l),
                    right: Box::new(r),
                }
            }
            IRExpr::Unary { op, operand } => IRExpr::Unary {
                op: op.clone(),
                operand: Box::new(self.expand_nested_macros(operand, depth, max_depth)),
            },
            IRExpr::MethodCall {
                object,
                method,
                args,
                generic_args,
            } => {
                let o = self.expand_nested_macros(object, depth, max_depth);
                let new_args: Vec<IRExpr> = args
                    .iter()
                    .map(|a| {
                        let mut a = a.clone();
                        self.expand_nested_macros(&mut a, depth, max_depth)
                    })
                    .collect();
                IRExpr::MethodCall {
                    object: Box::new(o),
                    method: method.clone(),
                    args: new_args,
                    generic_args: generic_args.clone(),
                }
            }
            IRExpr::MemberAccess { object, member } => IRExpr::MemberAccess {
                object: Box::new(self.expand_nested_macros(object, depth, max_depth)),
                member: member.clone(),
            },
            IRExpr::ArrayIndex { array, index } => IRExpr::ArrayIndex {
                array: Box::new(self.expand_nested_macros(array, depth, max_depth)),
                index: Box::new(self.expand_nested_macros(index, depth, max_depth)),
            },
            IRExpr::ArrayLiteral(elems) => IRExpr::ArrayLiteral(
                elems
                    .iter()
                    .map(|a| {
                        let mut a = a.clone();
                        self.expand_nested_macros(&mut a, depth, max_depth)
                    })
                    .collect(),
            ),
            IRExpr::TupleLiteral(elems) => IRExpr::TupleLiteral(
                elems
                    .iter()
                    .map(|a| {
                        let mut a = a.clone();
                        self.expand_nested_macros(&mut a, depth, max_depth)
                    })
                    .collect(),
            ),
            IRExpr::StructLiteral { name, fields } => IRExpr::StructLiteral {
                name: name.clone(),
                fields: fields
                    .iter()
                    .map(|(n, e)| {
                        let mut e = e.clone();
                        (
                            n.clone(),
                            self.expand_nested_macros(&mut e, depth, max_depth),
                        )
                    })
                    .collect(),
            },
            IRExpr::Cast { expr, target } => IRExpr::Cast {
                expr: Box::new(self.expand_nested_macros(expr, depth, max_depth)),
                target: target.clone(),
            },
            IRExpr::Bitcast { expr, target } => IRExpr::Bitcast {
                expr: Box::new(self.expand_nested_macros(expr, depth, max_depth)),
                target: target.clone(),
            },
            IRExpr::Assignment { target, value } => IRExpr::Assignment {
                target: Box::new(self.expand_nested_macros(target, depth, max_depth)),
                value: Box::new(self.expand_nested_macros(value, depth, max_depth)),
            },
            IRExpr::IndirectCall { callee, args } => {
                let c = self.expand_nested_macros(callee, depth, max_depth);
                let new_args: Vec<IRExpr> = args
                    .iter()
                    .map(|a| {
                        let mut a = a.clone();
                        self.expand_nested_macros(&mut a, depth, max_depth)
                    })
                    .collect();
                IRExpr::IndirectCall {
                    callee: Box::new(c),
                    args: new_args,
                }
            }
            // Leaves — no nested calls to expand.
            _ => expr.clone(),
        }
    }

    /// Evaluate an IR block at compile time. Returns the value of the
    /// first `Return` statement, or the tail expression (last Expression
    /// statement) if there is no explicit return.
    fn eval_ir_block(
        &self,
        block: &IRBlock,
        bindings: &mut HashMap<String, LitValue>,
    ) -> Option<LitValue> {
        let mut last_expr_val: Option<LitValue> = None;
        for stmt in &block.statements {
            match stmt {
                IRStmt::Return(Some(expr)) => {
                    return self.eval_ir_expr(expr, bindings);
                }
                IRStmt::Return(None) => {
                    return Some(LitValue::None);
                }
                IRStmt::Expression(expr) => {
                    // Track the value; the last Expression in a block is
                    // the implicit return (tail expression).
                    last_expr_val = self.eval_ir_expr(expr, bindings);
                }
                IRStmt::Declaration { name, init, .. } => {
                    if let Some(init_expr) = init
                        && let Some(val) = self.eval_ir_expr(init_expr, bindings)
                    {
                        bindings.insert(name.clone(), val);
                    }
                }
                IRStmt::If {
                    cond,
                    then_block,
                    else_block,
                } => {
                    let cond_val = self.eval_ir_expr(cond, bindings)?;
                    let is_true = match cond_val {
                        LitValue::Bool(b) => b,
                        LitValue::Int(n) => n != 0,
                        _ => return None,
                    };
                    if is_true {
                        return self.eval_ir_block(then_block, bindings);
                    } else if let Some(else_b) = else_block {
                        return self.eval_ir_block(else_b, bindings);
                    }
                }
                _ => {}
            }
        }
        last_expr_val
    }

    /// Evaluate an IR expression at compile time.
    fn eval_ir_expr(
        &self,
        expr: &IRExpr,
        bindings: &HashMap<String, LitValue>,
    ) -> Option<LitValue> {
        match expr {
            IRExpr::Literal(lit) => Some(lit.clone()),
            IRExpr::Variable(name) => bindings.get(name).cloned(),
            IRExpr::Binary { op, left, right } => {
                let l = self.eval_ir_expr(left, bindings)?;
                let r = self.eval_ir_expr(right, bindings)?;
                self.eval_binary_op(op, l, r)
            }
            IRExpr::Unary { op, operand } => {
                let v = self.eval_ir_expr(operand, bindings)?;
                self.eval_unary_op(op, v)
            }
            // Operator-trait method calls (e.g. `a.add(b)`) are produced by
            // the IR builder for every arithmetic/comparison operator. Fold
            // them back to the matching binary operation at compile time.
            IRExpr::MethodCall {
                object,
                method,
                args,
                ..
            } => {
                let op = match method.as_str() {
                    "add" => "+",
                    "sub" => "-",
                    "mul" => "*",
                    "div" => "/",
                    "rem" => "%",
                    "eq" => "==",
                    "ne" => "!=",
                    "lt" => "<",
                    "gt" => ">",
                    "le" => "<=",
                    "ge" => ">=",
                    _ => return None,
                };
                let l = self.eval_ir_expr(object, bindings)?;
                let r = self.eval_ir_expr(args.first()?, bindings)?;
                self.eval_binary_op(op, l, r)
            }
            // file() macro: returns current source file path
            IRExpr::Call { func, .. } if func == "file" => {
                Some(LitValue::Str(self.current_file.clone()))
            }
            // line() macro: returns current line number (best-effort: 0)
            IRExpr::Call { func, .. } if func == "line" => Some(LitValue::Int(0)),
            _ => None,
        }
    }

    fn eval_binary_op(&self, op: &str, l: LitValue, r: LitValue) -> Option<LitValue> {
        match (l, r) {
            (LitValue::Int(a), LitValue::Int(b)) => match op {
                "+" => Some(LitValue::Int(a + b)),
                "-" => Some(LitValue::Int(a - b)),
                "*" => Some(LitValue::Int(a * b)),
                "/" => {
                    if b != 0 {
                        Some(LitValue::Int(a / b))
                    } else {
                        None
                    }
                }
                "%" => {
                    if b != 0 {
                        Some(LitValue::Int(a % b))
                    } else {
                        None
                    }
                }
                "==" => Some(LitValue::Bool(a == b)),
                "!=" => Some(LitValue::Bool(a != b)),
                "<" => Some(LitValue::Bool(a < b)),
                ">" => Some(LitValue::Bool(a > b)),
                "<=" => Some(LitValue::Bool(a <= b)),
                ">=" => Some(LitValue::Bool(a >= b)),
                "&&" => Some(LitValue::Bool(a != 0 && b != 0)),
                "||" => Some(LitValue::Bool(a != 0 || b != 0)),
                _ => None,
            },
            (LitValue::Float(a), LitValue::Float(b)) => match op {
                "+" => Some(LitValue::Float(a + b)),
                "-" => Some(LitValue::Float(a - b)),
                "*" => Some(LitValue::Float(a * b)),
                "/" => {
                    if b != 0.0 {
                        Some(LitValue::Float(a / b))
                    } else {
                        None
                    }
                }
                "==" => Some(LitValue::Bool(a == b)),
                "!=" => Some(LitValue::Bool(a != b)),
                "<" => Some(LitValue::Bool(a < b)),
                ">" => Some(LitValue::Bool(a > b)),
                "<=" => Some(LitValue::Bool(a <= b)),
                ">=" => Some(LitValue::Bool(a >= b)),
                _ => None,
            },
            (LitValue::Str(a), LitValue::Str(b)) => match op {
                "+" => Some(LitValue::Str(a + &b)),
                "==" => Some(LitValue::Bool(a == b)),
                "!=" => Some(LitValue::Bool(a != b)),
                _ => None,
            },
            (LitValue::Bool(a), LitValue::Bool(b)) => match op {
                "==" => Some(LitValue::Bool(a == b)),
                "!=" => Some(LitValue::Bool(a != b)),
                "&&" => Some(LitValue::Bool(a && b)),
                "||" => Some(LitValue::Bool(a || b)),
                _ => None,
            },
            _ => None,
        }
    }

    fn eval_unary_op(&self, op: &str, v: LitValue) -> Option<LitValue> {
        match v {
            LitValue::Int(n) => match op {
                "-" => Some(LitValue::Int(-n)),
                "!" => Some(LitValue::Bool(n == 0)),
                _ => None,
            },
            LitValue::Float(f) => match op {
                "-" => Some(LitValue::Float(-f)),
                _ => None,
            },
            LitValue::Bool(b) => match op {
                "!" => Some(LitValue::Bool(!b)),
                _ => None,
            },
            _ => None,
        }
    }

    fn has_attr(attrs: &[Attribute], name: &str) -> bool {
        Attribute::has_attr(attrs, name)
    }

    fn ir_function_type(&self, name: &str) -> Option<DataType> {
        let function = self
            .ir
            .functions
            .iter()
            .chain(
                self.ir
                    .impls
                    .iter()
                    .flat_map(|implementation| &implementation.methods),
            )
            .find(|function| function.name == name)?;
        Some(DataType::Function {
            parameters: function
                .params
                .iter()
                .map(|parameter| parameter.ty.clone())
                .collect(),
            return_type: Box::new(function.return_type.clone()),
        })
    }

    /// Best-effort type inference for an IR expression. Used to infer the
    /// type of `var x = expr;` declarations that omit an explicit type, so
    /// that captured variables in lambdas get a concrete type instead of
    /// `None_` (which Cranelift cannot lower to a parameter).
    fn infer_expr_type(&self, e: &IRExpr) -> DataType {
        match e {
            IRExpr::Literal(LitValue::Int(_)) => DataType::Int,
            IRExpr::Literal(LitValue::Float(_)) => DataType::Float,
            IRExpr::Literal(LitValue::Bool(_)) => DataType::Bool,
            IRExpr::Literal(LitValue::Byte(_)) => DataType::Byte,
            IRExpr::Literal(LitValue::Str(_)) => DataType::Str,
            IRExpr::Literal(LitValue::None) => DataType::None_,
            IRExpr::Variable(name) => {
                match self.var_types.get(name).cloned().unwrap_or(DataType::Int) {
                    DataType::Reference(inner) => *inner,
                    other => other,
                }
            }
            IRExpr::StructLiteral { name, .. } => DataType::Struct(name.clone()),
            IRExpr::Call { func, .. } => {
                // Look up the function's return type among already-collected functions.
                for f in &self.ir.functions {
                    if f.name == *func {
                        return f.return_type.clone();
                    }
                }
                for implementation in &self.ir.impls {
                    if let Some(method) = implementation.methods.iter().find(|f| f.name == *func) {
                        return method.return_type.clone();
                    }
                }
                DataType::Int
            }
            IRExpr::MethodCall {
                object,
                method,
                args,
                ..
            } => {
                if method == "recv_str" {
                    return DataType::Str;
                }
                // Struct constructor: Type::new(...)
                if method == "new"
                    && let IRExpr::Variable(name) = object.as_ref()
                    && self.structs.contains_key(name)
                {
                    return DataType::Struct(name.clone());
                }
                let obj_ty = self.infer_expr_type(object);
                if method == "add"
                    && (matches!(obj_ty, DataType::Str)
                        || args
                            .iter()
                            .any(|arg| matches!(self.infer_expr_type(arg), DataType::Str)))
                {
                    return DataType::Str;
                }
                if let DataType::Struct(sname) = &obj_ty {
                    let full = format!("{}::{}", sname, method);
                    for f in &self.ir.functions {
                        if f.name == full {
                            return f.return_type.clone();
                        }
                    }
                    let (receiver_base, receiver_args) =
                        parse_generic_type_name(sname).unwrap_or((sname.clone(), Vec::new()));
                    for implementation in &self.ir.impls {
                        let implementation_base = implementation
                            .struct_name
                            .split('<')
                            .next()
                            .unwrap_or(&implementation.struct_name);
                        if implementation_base != receiver_base {
                            continue;
                        }
                        let bindings = implementation
                            .generic_params
                            .iter()
                            .cloned()
                            .zip(receiver_args.iter().cloned())
                            .collect::<HashMap<_, _>>();
                        if let Some(function) = implementation
                            .methods
                            .iter()
                            .find(|function| function.name.ends_with(&format!("::{}", method)))
                        {
                            return substitute_ir_data_type(&function.return_type, &bindings);
                        }
                    }
                }
                let owner_name = match &obj_ty {
                    DataType::Str => "str",
                    DataType::Int => "int",
                    DataType::Float => "float",
                    DataType::Bool => "bool",
                    DataType::Byte => "byte",
                    DataType::Array(_) => "array",
                    DataType::Struct(name) => name.split('<').next().unwrap_or(name),
                    _ => "",
                };
                if !owner_name.is_empty() {
                    let full = format!("{}::{}", owner_name, method);
                    for implementation in &self.ir.impls {
                        if implementation.struct_name == owner_name {
                            if let Some(function) = implementation
                                .methods
                                .iter()
                                .find(|function| function.name.ends_with(&format!("::{}", method)))
                            {
                                return function.return_type.clone();
                            }
                        }
                    }
                    for function in &self.ir.functions {
                        if function.name == full {
                            return function.return_type.clone();
                        }
                    }
                }
                DataType::Int
            }
            IRExpr::Binary { op, left, right } => {
                if matches!(
                    op.as_str(),
                    "==" | "!=" | "<" | ">" | "<=" | ">=" | "&&" | "||"
                ) {
                    return DataType::Bool;
                }
                let lt = self.infer_expr_type(left);
                let rt = self.infer_expr_type(right);
                if matches!(lt, DataType::Float) || matches!(rt, DataType::Float) {
                    return DataType::Float;
                }
                // String concatenation: if either side is str, result is str.
                if op == "+" && (matches!(lt, DataType::Str) || matches!(rt, DataType::Str)) {
                    return DataType::Str;
                }
                lt
            }
            IRExpr::Unary { op, operand } => match op.as_str() {
                "!" => DataType::Bool,
                "&" => DataType::Reference(Box::new(self.infer_expr_type(operand))),
                "*" => match self.infer_expr_type(operand) {
                    DataType::Pointer(inner) => *inner,
                    _ => DataType::Unknown,
                },
                _ => self.infer_expr_type(operand),
            },
            IRExpr::Cast { target, .. } => target.clone(),
            IRExpr::Bitcast { target, .. } => target.clone(),
            IRExpr::ArrayIndex { array, .. } => match self.infer_expr_type(array) {
                DataType::Str => DataType::Str,
                DataType::Array(element) => *element,
                _ => DataType::Int,
            },
            IRExpr::Assignment { target, .. } => self.infer_expr_type(target),
            IRExpr::ArrayLiteral(_) => DataType::Array(Box::new(DataType::Unknown)),
            IRExpr::TupleLiteral(elements) => DataType::Tuple(
                elements
                    .iter()
                    .map(|element| self.infer_expr_type(element))
                    .collect(),
            ),
            IRExpr::MemberAccess { object, member } => {
                if let DataType::Tuple(elements) = self.infer_expr_type(object)
                    && let Ok(index) = member.parse::<usize>()
                {
                    return elements.get(index).cloned().unwrap_or(DataType::Unknown);
                }
                DataType::Int
            }
            IRExpr::FuncRef(name) => self.ir_function_type(name).unwrap_or(DataType::Unknown),
            IRExpr::Closure { func, .. } => self.ir_function_type(func).unwrap_or(DataType::Unknown),
            IRExpr::IndirectCall { callee, .. } => match self.infer_expr_type(callee) {
                DataType::Function { return_type, .. } => *return_type,
                _ => DataType::Unknown,
            },
            IRExpr::None => DataType::None_,
        }
    }

    fn enum_payload_type(
        &self,
        scrutinee_type: &DataType,
        enum_name: &str,
        variant_name: &str,
        payload_index: usize,
    ) -> DataType {
        let Some(payload_type) = self
            .enum_payload_types
            .get(&(enum_name.to_string(), variant_name.to_string()))
            .and_then(|types| types.get(payload_index))
        else {
            return DataType::Int;
        };
        let DataType::Struct(type_param) = payload_type else {
            return payload_type.clone();
        };
        let Some(generic_params) = self.enum_generic_params.get(enum_name) else {
            return payload_type.clone();
        };
        let Some(generic_index) = generic_params.iter().position(|param| param == type_param)
        else {
            return payload_type.clone();
        };
        let DataType::Struct(scrutinee_name) = scrutinee_type else {
            return payload_type.clone();
        };
        let Some((_, arguments)) = scrutinee_name.split_once('<') else {
            return payload_type.clone();
        };
        let Some(argument) = arguments
            .trim_end_matches('>')
            .split(',')
            .nth(generic_index)
        else {
            return payload_type.clone();
        };
        match argument.trim() {
            "int" => DataType::Int,
            "float" => DataType::Float,
            "str" => DataType::Str,
            "bool" => DataType::Bool,
            "byte" => DataType::Byte,
            other => DataType::Struct(other.to_string()),
        }
    }

    // ==================== Lambda compilation ====================

    /// Compile a lambda expression into an anonymous IR function.
    ///
    /// Captures `var` variables from the enclosing scope by:
    /// 1. Scanning the lambda body for free identifiers (not bound by the
    ///    lambda's own parameters or inner declarations).
    /// 2. Filtering those against the enclosing function's variable table
    ///    (`var_types`) to determine which are actually captured and their
    ///    types.
    /// 3. Adding captured variables as leading parameters to the generated
    ///    anonymous function (`__lambda_N`).
    ///
    /// Returns `(function_name, captured_vars)` where `captured_vars` is a
    /// list of `(name, type)` pairs. Call sites must prepend the current
    /// values of captured variables as leading arguments.
    fn compile_lambda_function(&mut self, lambda: &Lambda) -> (String, Vec<(String, DataType)>) {
        let name = format!("__lambda_{}", self.lambda_counter);
        self.lambda_counter += 1;

        // Collect lambda parameter names (these are bound, not captured).
        let param_names: Vec<String> = lambda
            .get_parameters()
            .map(|ps| ps.iter().map(|p| p.get_name().to_string()).collect())
            .unwrap_or_default();

        // Collect free variable names referenced in the lambda body.
        let mut bound: HashSet<String> = param_names.iter().cloned().collect();
        let mut free_names: Vec<String> = Vec::new();
        collect_free_vars_from_block(lambda.get_body(), &mut bound, &mut free_names);

        // Filter free vars to those that exist in the enclosing scope.
        let mut captured: Vec<(String, DataType)> = Vec::new();
        for n in &free_names {
            if let Some(ty) = self.var_types.get(n)
                && !captured.iter().any(|(cn, _)| cn == n)
            {
                captured.push((n.clone(), ty.clone()));
            }
        }

        // Build the full parameter list: captured vars first, then lambda params.
        let mut params: Vec<IRParam> = Vec::new();
        for (cn, ct) in &captured {
            params.push(IRParam {
                name: cn.clone(),
                ty: ct.clone(),
            });
        }
        if let Some(ps) = lambda.get_parameters() {
            for p in ps {
                let pname = p.get_name().to_string();
                let pty = self.ast_type_to_data_type(p.get_type());
                params.push(IRParam {
                    name: pname,
                    ty: pty,
                });
            }
        }

        let return_type = lambda
            .get_return_type()
            .map(|t| self.ast_type_to_data_type(Some(t)))
            .unwrap_or(DataType::None_);

        // Save the enclosing function's compilation context.
        let saved_function = self.current_function.take();
        let saved_return = self.current_function_return.clone();
        let saved_ir_function = self.current_ir_function.take();
        let saved_block = std::mem::take(&mut self.current_block);
        let saved_in_function = self.in_function;
        let saved_var_types = std::mem::take(&mut self.var_types);
        let saved_generic_stack = self.generic_stack.clone();

        // Register captured vars + lambda params in the lambda's var_types.
        for p in &params {
            self.var_types.insert(p.name.clone(), p.ty.clone());
        }

        // Push generic params from the lambda (combined with enclosing ones).
        let mut combined_generics: Vec<String> = Vec::new();
        for g in lambda.get_generic_params() {
            if !combined_generics.contains(g) {
                combined_generics.push(g.clone());
            }
        }
        self.push_generic_scope(&combined_generics);

        self.current_function = Some(name.clone());
        self.in_function = true;
        self.current_function_return = return_type.clone();
        self.current_ir_function = Some(IRFunction {
            name: name.clone(),
            // Lambdas are emitted as concrete functions (not monomorphized):
            // the generic scope above still lets type names like `T` resolve
            // within the body, but the function itself is not marked generic
            // so the monomorphizer keeps it as-is and call sites resolve.
            generic_params: Vec::new(),
            generic_bounds: Vec::new(),
            params: params.clone(),
            return_type: return_type.clone(),
            body: None,
            is_main: false,
            is_method: false,
            struct_name: None,
            attributes: Vec::new(),
            is_variadic: false,
        });

        // Compile the lambda body in this fresh context.
        lambda.get_body().accept(self);

        // Register the anonymous function.
        self.finish_function();

        // Restore the enclosing function's context.
        self.pop_generic_scope();
        self.current_function = saved_function;
        self.current_function_return = saved_return;
        self.current_ir_function = saved_ir_function;
        self.current_block = saved_block;
        self.in_function = saved_in_function;
        self.var_types = saved_var_types;
        self.generic_stack = saved_generic_stack;

        (name, captured)
    }
}

impl Default for IRBuilder {
    fn default() -> Self {
        Self::new()
    }
}

// ==================== AstVisitor 实现 ====================

impl AstVisitor for IRBuilder {
    fn visit_program(&mut self, _node: &Program) {
        // 在 build() 中处理
    }

    fn visit_struct_definition(&mut self, node: &StructDefinition) {
        let name = node.get_name().to_string();
        let generic_params = node.get_generic_params().clone();

        self.push_generic_scope(&generic_params);

        let fields: Vec<IRField> = node
            .get_fields()
            .iter()
            .map(|f| IRField {
                name: f.name.clone(),
                ty: self.ast_type_to_data_type(f.field_type.as_deref()),
            })
            .collect();

        self.pop_generic_scope();

        let struct_attrs = node.get_attributes().clone();

        let ir_struct = IRStruct {
            name: name.clone(),
            generic_params: generic_params.clone(),
            fields,
            attributes: struct_attrs,
        };

        self.structs.insert(name.clone(), ir_struct.clone());
        self.ir.structs.push(ir_struct);
    }

    fn visit_enum_definition(&mut self, node: &EnumDefinition) {
        let name = node.get_name().to_string();
        let generic_params = node.get_generic_params().clone();

        self.push_generic_scope(&generic_params);

        let mut fields = vec![IRField {
            name: "_tag".to_string(),
            ty: DataType::Int,
        }];

        let mut payload_types_by_variant = Vec::new();
        let mut variant_idx = 0i32;
        for variant in node.get_variants() {
            self.variant_indices
                .insert((name.clone(), variant.name.clone()), variant_idx);
            let payload_types = variant
                .payload_types
                .iter()
                .map(|payload| self.ast_type_to_data_type(Some(payload.as_ref())))
                .collect::<Vec<_>>();
            self.enum_payload_types
                .insert((name.clone(), variant.name.clone()), payload_types.clone());
            payload_types_by_variant.push(payload_types);
            variant_idx += 1;
        }

        let payload_count = payload_types_by_variant
            .iter()
            .map(Vec::len)
            .max()
            .unwrap_or(0);
        fields.extend((0..payload_count).map(|index| IRField {
            name: format!("_{}", index),
            // Enum payloads share word-sized slots, like other runtime values.
            ty: DataType::Int,
        }));

        self.enum_generic_params
            .insert(name.clone(), generic_params.clone());
        let mut enum_attrs = node.get_attributes().clone();
        enum_attrs.push(Attribute::new("__enum"));
        let ir_struct = IRStruct {
            name: name.clone(),
            generic_params: generic_params.clone(),
            fields,
            attributes: enum_attrs,
        };
        self.structs.insert(name.clone(), ir_struct.clone());
        self.ir.structs.push(ir_struct);

        self.pop_generic_scope();

        // Generate variant constructor methods
        let mut methods = Vec::new();
        variant_idx = 0;
        for (variant, payload_types) in node.get_variants().iter().zip(payload_types_by_variant) {
            let ctor_name = format!("{}::{}", name, variant.name);

            let mut body_stmts = Vec::new();

            body_stmts.push(IRStmt::Assignment {
                target: IRExpr::MemberAccess {
                    object: Box::new(IRExpr::Variable("self".to_string())),
                    member: "_tag".to_string(),
                },
                value: IRExpr::Literal(LitValue::Int(variant_idx as i64)),
            });

            let mut params = vec![IRParam {
                name: "self".to_string(),
                ty: DataType::Struct(name.clone()),
            }];
            for payload_index in 0..payload_types.len() {
                let payload_name = format!("__payload_{}", payload_index);
                body_stmts.push(IRStmt::Assignment {
                    target: IRExpr::MemberAccess {
                        object: Box::new(IRExpr::Variable("self".to_string())),
                        member: format!("_{}", payload_index),
                    },
                    value: IRExpr::Variable(payload_name.clone()),
                });
                params.push(IRParam {
                    name: payload_name,
                    ty: payload_types[payload_index].clone(),
                });
            }

            body_stmts.push(IRStmt::Return(Some(IRExpr::Variable("self".to_string()))));

            let ir_func = IRFunction {
                name: ctor_name.clone(),
                generic_params: generic_params.clone(),
                generic_bounds: Vec::new(),
                params,
                return_type: DataType::Struct(name.clone()),
                body: Some(IRBlock {
                    statements: body_stmts,
                }),
                is_main: false,
                is_method: true,
                struct_name: Some(name.clone()),
                attributes: vec![],
                is_variadic: false,
            };

            self.methods
                .entry(name.clone())
                .or_default()
                .push(ir_func.clone());
            methods.push(ir_func);

            variant_idx += 1;
        }

        let ir_impl = IRImpl {
            struct_name: name.clone(),
            trait_name: None,
            generic_params,
            methods,
            attributes: Vec::new(),
        };
        self.ir.impls.push(ir_impl);
    }

    fn visit_impl_block(&mut self, node: &ImplBlock) {
        let struct_name = node.get_struct_name().to_string();
        let generic_params = node.get_generic_params().clone();

        // Build the full struct name with generic parameters for consistent
        // lookup.  The parser may already include generic parameters in
        // struct_name (e.g. "Vec<T>"), so we must not double-append them.
        //
        // Case A — parser already included generics:
        //   struct_name = "Vec<T>", generic_params = ["T"]
        //     → full_struct_name = "Vec<T>"  (already correct)
        //
        // Case B — parser did not include generics:
        //   struct_name = "Vec",   generic_params = ["T"]
        //     → full_struct_name = "Vec<T>"  (build it here)
        //
        // Case C — no generics:
        //   struct_name = "Point", generic_params = []
        //     → full_struct_name = "Point"
        let full_struct_name = if struct_name.contains('<') {
            // Already has generics embedded, use as-is
            struct_name.clone()
        } else if generic_params.is_empty() {
            struct_name.clone()
        } else {
            format!("{}<{}>", struct_name, generic_params.join(", "))
        };

        self.current_struct = Some(full_struct_name.clone());
        self.in_impl = true;
        self.push_generic_scope(&generic_params);

        let mut methods = Vec::new();

        for item in node.get_items() {
            match item {
                ImplItem::Method(func) | ImplItem::Convert(func) => {
                    // 保存当前状态
                    let prev_function = self.current_function.clone();
                    let prev_return = self.current_function_return.clone();
                    let prev_block = std::mem::take(&mut self.current_block);
                    let prev_ir_func = self.current_ir_function.take();
                    let prev_expr_stack = std::mem::take(&mut self.expr_stack);
                    let prev_in_function = self.in_function;

                    // 处理方法
                    func.accept(self);

                    // 提取方法
                    if let Some(mut ir_func) = self.current_ir_function.take() {
                        ir_func.body = Some(IRBlock {
                            statements: std::mem::take(&mut self.current_block),
                        });
                        ir_func.struct_name = Some(full_struct_name.clone());
                        ir_func.is_method = true;

                        // 保存方法名供后续查找
                        let _method_name = ir_func.name.clone();
                        methods.push(ir_func.clone());
                        self.methods
                            .entry(full_struct_name.clone())
                            .or_default()
                            .push(ir_func);
                    }

                    // 恢复状态
                    self.current_function = prev_function;
                    self.current_function_return = prev_return;
                    self.current_block = prev_block;
                    self.current_ir_function = prev_ir_func;
                    self.expr_stack = prev_expr_stack;
                    self.in_function = prev_in_function;
                }
            }
        }

        self.pop_generic_scope();
        self.current_struct = None;
        self.in_impl = false;

        // A type implementing the `Drop` trait gets automatic cleanup at
        // scope exit (if it defines a one-argument drop method).
        let trait_name = node.get_trait_name().map(str::to_string);
        let implements_drop = trait_name
            .as_deref()
            .is_some_and(|t| t == "Drop" || t.ends_with("::Drop"));
        if implements_drop
            && methods
                .iter()
                .any(|m| m.name.ends_with("::drop") && m.params.len() == 1)
        {
            let base = struct_name.split('<').next().unwrap_or(&struct_name);
            self.drop_types.insert(struct_name.clone());
            self.drop_types.insert(base.to_string());
        }
        let ir_impl = IRImpl {
            struct_name,
            trait_name,
            generic_params,
            methods,
            attributes: Vec::new(),
        };
        self.ir.impls.push(ir_impl);
    }

    fn visit_function(&mut self, node: &Function) {
        let name = node.get_name().to_string();
        let is_main = name == "main";
        let is_method = self.current_struct.is_some();

        // 提取泛型参数
        let generic_params = self.extract_generic_params(node);

        self.current_function = Some(name.clone());
        self.in_function = true;
        self.push_generic_scope(&generic_params);
        // Fresh variable-type table for this function's scope.
        self.var_types.clear();

        // 解析参数
        let mut params: Vec<IRParam> = node
            .get_parameters()
            .map(|ps| {
                ps.iter()
                    .map(|p| {
                        let pname = p.get_name().to_string();
                        let ty = if pname == "self" {
                            if let Some(s) = &self.current_struct {
                                if s == "str" {
                                    DataType::Str
                                } else {
                                    DataType::Struct(s.clone())
                                }
                            } else {
                                self.ast_type_to_data_type(p.get_type())
                            }
                        } else {
                            self.ast_type_to_data_type(p.get_type())
                        };
                        self.var_types.insert(pname.clone(), ty.clone());
                        IRParam { name: pname, ty }
                    })
                    .collect()
            })
            .unwrap_or_default();

        // For methods without explicit self parameter
        // prepend self as the first parameter
        if is_method
            && !params.iter().any(|p| p.name == "self")
            && let Some(ref sname) = self.current_struct
        {
            params.insert(
                0,
                IRParam {
                    name: "self".to_string(),
                    ty: DataType::Struct(sname.clone()),
                },
            );
        }

        // 解析返回类型
        let return_type = if is_main {
            DataType::Int
        } else if let Some(ret) = node.get_return_type() {
            self.ast_type_to_data_type(Some(ret))
        } else {
            DataType::None_
        };
        self.current_function_return = return_type.clone();

        // 创建 IR 函数
        let full_name = if is_method {
            if let Some(s) = &self.current_struct {
                format!("{}::{}", s, name)
            } else {
                name.clone()
            }
        } else {
            name.clone()
        };

        self.current_ir_function = Some(IRFunction {
            name: full_name.clone(),
            generic_params: generic_params.clone(),
            generic_bounds: node.get_generic_bounds().to_vec(),
            params: params.clone(),
            return_type: return_type.clone(),
            body: None,
            is_main,
            is_method,
            struct_name: self.current_struct.clone(),
            attributes: node.get_attributes().clone(),
            is_variadic: false,
        });

        // 处理函数体
        if let Some(body) = node.get_body() {
            // 先注册 self 参数（如果是方法）
            if is_method && self.current_struct.is_some() {
                // self 作为隐式参数
            }
            body.accept(self);
        }

        // Capture #[expand] function body for compile-time evaluation.
        // The body IR is cloned before finish_function moves current_block.
        if Attribute::has_attr(node.get_attributes(), "expand") {
            let param_names: Vec<String> = params
                .iter()
                .filter(|p| p.name != "self")
                .map(|p| p.name.clone())
                .collect();
            let body_block = IRBlock {
                statements: self.current_block.clone(),
            };
            self.expand_functions
                .insert(name.clone(), (param_names, body_block));
        }

        self.pop_generic_scope();

        // 如果是普通函数，立即结束；方法由 impl 块处理
        if !is_method {
            self.finish_function();
        }
    }

    fn visit_block(&mut self, node: &Block) {
        let saved_var_types = self.var_types.clone();
        let saved_lambda_captures = self.lambda_captures.clone();
        let saved_scope_locals = std::mem::take(&mut self.scope_locals);
        for stmt in node.get_statements() {
            stmt.accept(self);
        }
        // Automatic Drop: emit drop() calls for locals whose struct type
        // defines a drop method, in reverse declaration order. Only reached
        // on the normal fall-through path of the block.
        let locals = std::mem::replace(&mut self.scope_locals, saved_scope_locals);
        let tail_ret = matches!(self.current_block.last(), Some(IRStmt::Return(Some(_))));
        let hard_term = matches!(
            self.current_block.last(),
            Some(IRStmt::Return(None)) | Some(IRStmt::Break) | Some(IRStmt::Continue)
        );
        if !hard_term {
            // If the block ends with `return expr`, emit drops before the
            // return instead of after it (unreachable code).
            let insert_at = if tail_ret {
                self.current_block.len() - 1
            } else {
                self.current_block.len()
            };
            let mut drops = Vec::new();
            for (name, ty) in locals.into_iter().rev() {
                let DataType::Struct(sname) = &ty else {
                    continue;
                };
                let base = sname.split('<').next().unwrap_or(sname.as_str());
                if self.drop_types.contains(base) || self.drop_types.contains(sname.as_str()) {
                    if tail_ret
                        && let Some(IRStmt::Return(Some(ret_expr))) = self.current_block.last()
                        && expr_mentions_var(ret_expr, &name)
                    {
                        continue;
                    }
                    drops.push(IRStmt::Expression(IRExpr::MethodCall {
                        object: Box::new(IRExpr::Variable(name)),
                        method: "drop".to_string(),
                        args: Vec::new(),
                        generic_args: Vec::new(),
                    }));
                }
            }
            self.current_block.splice(insert_at..insert_at, drops);
        }
        self.var_types = saved_var_types;
        self.lambda_captures = saved_lambda_captures;
    }

    fn visit_declaration(&mut self, node: &Declaration) {
        if self.in_function && node.source_line() > 0 {
            self.current_block
                .push(IRStmt::DebugLocation(node.source_line()));
        }
        let name = node.get_name().to_string();
        let orig_type = node.get_type();
        let ty = self.ast_type_to_data_type(orig_type);

        // Extract fixed-size array size if applicable
        // Extract fixed-size array sizes for multi-dimensional arrays
        let (arr_size, inner_size): (Option<IRExpr>, Option<IRExpr>) =
            if node.get_initializer().is_none()
                && let Some(tp) = orig_type
            {
                if let Some(arr) = tp.as_type_any().downcast_ref::<ArrayType>() {
                    let outer_size = if let Some(size_expr) = arr.get_size() {
                        size_expr.accept(self);
                        Some(self.pop_expr())
                    } else {
                        None
                    };
                    // Check if element type is also an array (for 2D)
                    let inner_arr = arr.get_element_type();
                    let inner_size =
                        if let Some(inner) = inner_arr.as_type_any().downcast_ref::<ArrayType>() {
                            if let Some(size_expr) = inner.get_size() {
                                size_expr.accept(self);
                                Some(self.pop_expr())
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                    (outer_size, inner_size)
                } else {
                    (None, None)
                }
            } else {
                (None, None)
            };

        let init = if let Some(init_expr) = node.get_initializer() {
            // The initializer may be a control-flow expression (if/match/block)
            // which the AST layer represents by implementing Statement +
            // Expression on the same struct.  All of these go through the
            // sub-builder path so that branch-level Return(Some(v)) is
            // converted to a plain Expression(v) and the overall produced
            // value is returned as the init expr.
            //
            // Pure expressions (literals, variables, calls, binary ops, ...)
            // that push a single value onto expr_stack skip the sub-builder.
            let is_stmt_like = init_expr.as_any().downcast_ref::<Block>().is_some()
                || init_expr.as_any().downcast_ref::<IfStatement>().is_some()
                || init_expr
                    .as_any()
                    .downcast_ref::<MatchExpression>()
                    .is_some();
            if is_stmt_like {
                let mut sub = IRBuilder::new();
                sub.generic_stack = self.generic_stack.clone();
                sub.structs = self.structs.clone();
                sub.variant_indices = self.variant_indices.clone();
                sub.enum_payload_types = self.enum_payload_types.clone();
                sub.enum_generic_params = self.enum_generic_params.clone();
                sub.methods = self.methods.clone();
                sub.var_types = self.var_types.clone();
                sub.lambda_captures = self.lambda_captures.clone();
                sub.drop_types = self.drop_types.clone();
                sub.in_function = self.in_function;
                // If it's a Block, iterate its statements. Otherwise run the
                // `accept` on the node directly (it already implements
                // Statement visitor dispatch).
                if let Some(block) = init_expr.as_any().downcast_ref::<Block>() {
                    for stmt in block.get_statements() {
                        stmt.accept(&mut sub);
                    }
                } else {
                    init_expr.accept(&mut sub);
                }
                // Extract the value from the last Return statement (control
                // flow blocks lower branches as IRStmt::Return of the tail
                // value).  Convert Return → Expression so subsequent Cranelift
                // translation doesn't prematurely exit the enclosing function.
                let mut expr = IRExpr::None;
                for stmt in sub.current_block.iter_mut().rev() {
                    if let IRStmt::Return(Some(val)) = stmt {
                        expr = val.clone();
                        *stmt = IRStmt::Expression(val.clone());
                        break;
                    } else if matches!(stmt, IRStmt::Return(None)) {
                        *stmt = IRStmt::Expression(IRExpr::None);
                        break;
                    }
                }
                // Copy sub-builder's statements to the parent block
                self.current_block.extend(sub.current_block);
                // Copy sub-builder's variable types to parent so type resolution works
                for (name, ty) in sub.var_types {
                    self.var_types.insert(name, ty);
                }
                Some(expr)
            } else {
                init_expr.accept(self);
                let expr = self.pop_expr();
                Some(expr)
            }
        } else {
            // For fixed-size arrays without an initializer, generate a call
            // to gobol_array_new_with_size(size) or gobol_array_new_2d(rows, cols)
            if let Some(size) = arr_size {
                if let Some(inner) = inner_size {
                    // 2D array: gobol_array_new_2d(rows, cols)
                    Some(IRExpr::Call {
                        func: "gobol_array_new_2d".to_string(),
                        args: vec![size, inner],
                        generic_args: vec![],
                    })
                } else {
                    // 1D array: gobol_array_new_with_size(size)
                    Some(IRExpr::Call {
                        func: "gobol_array_new_with_size".to_string(),
                        args: vec![size],
                        generic_args: vec![],
                    })
                }
            } else {
                None
            }
        };

        // If the declaration omitted an explicit type, infer it from the
        // initializer so that lambda captures get a concrete type (Cranelift
        // cannot lower None_/Unknown to a function parameter).
        let ty = if matches!(ty, DataType::None_ | DataType::Unknown) {
            if let Some(e) = &init {
                let inferred = self.infer_expr_type(e);
                if matches!(inferred, DataType::None_) {
                    DataType::Int
                } else {
                    inferred
                }
            } else {
                DataType::Int
            }
        } else if matches!(ty, DataType::Array(_)) {
            // Preserve array type (fixed-size arrays lose size info here,
            // but the Cranelift backend will handle initialization separately)
            ty
        } else {
            ty
        };

        // 顶层（非函数内）可变 `var` 声明收集为跨函数共享的全局变量；
        // 其余（函数局部、或顶层只读 `val`）按常规声明处理。
        if !self.in_function && node.get_keyword() == "var" {
            self.globals.push((name, ty, init));
        } else {
            // Track variables bound to a lambda so indirect calls can supply
            // the captured variables as leading arguments.
            let recorded = match &init {
                Some(IRExpr::FuncRef(fname)) => {
                    if let Some((lname, caps)) = &self.last_lambda
                        && lname == fname
                    {
                        Some((lname.clone(), caps.clone()))
                    } else {
                        self.lambda_captures.get(fname).cloned()
                    }
                }
                Some(IRExpr::Variable(other)) => self.lambda_captures.get(other).cloned(),
                _ => None,
            };
            match recorded {
                Some(entry) => {
                    self.lambda_captures.insert(name.clone(), entry);
                }
                None => {
                    self.lambda_captures.remove(&name);
                }
            }
            self.current_block.push(IRStmt::Declaration {
                name: name.clone(),
                ty: ty.clone(),
                init,
            });
            self.var_types.insert(name.clone(), ty.clone());
            self.scope_locals.push((name, ty));
        }
    }

    fn visit_expression_statement(&mut self, node: &ExpressionStatement) {
        if node.source_line() > 0 {
            self.current_block
                .push(IRStmt::DebugLocation(node.source_line()));
        }
        if let Some(expr) = node.get_expression() {
            expr.accept(self);
            let ir_expr = self.pop_expr();

            if node.tail {
                self.current_block.push(IRStmt::Return(Some(ir_expr)));
            } else {
                self.current_block.push(IRStmt::Expression(ir_expr));
            }
        }
    }

    fn visit_return_statement(&mut self, node: &ReturnStatement) {
        if node.source_line() > 0 {
            self.current_block
                .push(IRStmt::DebugLocation(node.source_line()));
        }
        let value = if let Some(expr) = node.get_value() {
            expr.accept(self);
            Some(self.pop_expr())
        } else {
            None
        };
        let mut drops = Vec::new();
        for (name, ty) in self.scope_locals.iter().rev() {
            let DataType::Struct(sname) = ty else {
                continue;
            };
            let base = sname.split('<').next().unwrap_or(sname.as_str());
            if self.drop_types.contains(base) || self.drop_types.contains(sname.as_str()) {
                if let Some(ref ret_expr) = value
                    && expr_mentions_var(ret_expr, name)
                {
                    continue;
                }
                drops.push(IRStmt::Expression(IRExpr::MethodCall {
                    object: Box::new(IRExpr::Variable(name.clone())),
                    method: "drop".to_string(),
                    args: Vec::new(),
                    generic_args: Vec::new(),
                }));
            }
        }
        drops.push(IRStmt::Return(value));
        self.current_block.extend(drops);
    }

    fn visit_if_statement(&mut self, node: &IfStatement) {
        if node.source_line() > 0 {
            self.current_block
                .push(IRStmt::DebugLocation(node.source_line()));
        }
        // 条件
        let cond = if let Some(c) = node.get_condition() {
            c.accept(self);
            self.pop_expr()
        } else {
            IRExpr::Literal(LitValue::Bool(false))
        };

        // then 分支 — visit with self (preserving current_struct & structs
        // context) by swapping out current_block.
        let then_block = if let Some(then_branch) = node.get_then_branch() {
            let saved = std::mem::take(&mut self.current_block);
            then_branch.accept(self);

            IRBlock {
                statements: std::mem::replace(&mut self.current_block, saved),
            }
        } else {
            IRBlock { statements: vec![] }
        };

        // else 分支
        let else_block = if let Some(else_branch) = node.get_else_branch() {
            let saved = std::mem::take(&mut self.current_block);
            else_branch.accept(self);
            Some(IRBlock {
                statements: std::mem::replace(&mut self.current_block, saved),
            })
        } else {
            None
        };

        self.current_block.push(IRStmt::If {
            cond,
            then_block,
            else_block,
        });
    }

    fn visit_while_statement(&mut self, node: &WhileStatement) {
        if node.source_line() > 0 {
            self.current_block
                .push(IRStmt::DebugLocation(node.source_line()));
        }
        let cond = if let Some(c) = node.get_condition() {
            c.accept(self);
            self.pop_expr()
        } else {
            IRExpr::Literal(LitValue::Bool(false))
        };

        let mut body = if let Some(b) = node.get_body() {
            let saved = std::mem::take(&mut self.current_block);
            b.accept(self);
            IRBlock {
                statements: std::mem::replace(&mut self.current_block, saved),
            }
        } else {
            IRBlock { statements: vec![] }
        };

        if node.source_line() > 0 {
            body.statements
                .insert(0, IRStmt::DebugLocation(node.source_line()));
        }
        self.current_block.push(IRStmt::While { cond, body });
    }

    fn visit_break_statement(&mut self, node: &BreakStatement) {
        if node.source_line() > 0 {
            self.current_block
                .push(IRStmt::DebugLocation(node.source_line()));
        }
        for (name, ty) in self.scope_locals.iter().rev() {
            let DataType::Struct(sname) = ty else {
                continue;
            };
            let base = sname.split('<').next().unwrap_or(sname.as_str());
            if self.drop_types.contains(base) || self.drop_types.contains(sname.as_str()) {
                self.current_block.push(IRStmt::Expression(IRExpr::MethodCall {
                    object: Box::new(IRExpr::Variable(name.clone())),
                    method: "drop".to_string(),
                    args: Vec::new(),
                    generic_args: Vec::new(),
                }));
            }
        }
        self.current_block.push(IRStmt::Break);
    }

    fn visit_continue_statement(&mut self, node: &ContinueStatement) {
        if node.source_line() > 0 {
            self.current_block
                .push(IRStmt::DebugLocation(node.source_line()));
        }
        for (name, ty) in self.scope_locals.iter().rev() {
            let DataType::Struct(sname) = ty else {
                continue;
            };
            let base = sname.split('<').next().unwrap_or(sname.as_str());
            if self.drop_types.contains(base) || self.drop_types.contains(sname.as_str()) {
                self.current_block.push(IRStmt::Expression(IRExpr::MethodCall {
                    object: Box::new(IRExpr::Variable(name.clone())),
                    method: "drop".to_string(),
                    args: Vec::new(),
                    generic_args: Vec::new(),
                }));
            }
        }
        self.current_block.push(IRStmt::Continue);
    }

    // ==================== Expressions ====================

    fn visit_identifier(&mut self, node: &Identifier) {
        let name = node.get_name().to_string();

        // 检查是否是泛型参数
        if let Some(_ty) = self.lookup_generic(&name) {
            self.push_expr(IRExpr::Variable(name));
            return;
        }

        // 检查是否是 self
        if name == "self" {
            self.push_expr(IRExpr::Variable("self".to_string()));
            return;
        }

        // Inside a method body, bare field names (e.g. `_start`) are implicit
        // `self._start` accesses. Resolve them to MemberAccess so the backend
        // loads from the struct pointer instead of treating them as undefined
        // local variables (which would silently return 0).
        // BUT: don't override if there's already a local variable (parameter) with this name.
        if let Some(ref sname) = self.current_struct {
            if self.var_types.contains_key(&name) {
                // There's a local variable/parameter with this name — use it
                self.push_expr(IRExpr::Variable(name));
                return;
            }
            // Try looking up the struct by its name. The current_struct may
            // include generic parameters (e.g. "Vec<T>"), but the structs map
            // stores them without generics (e.g. "Vec"). Try both forms.
            let lookup_name = if let Some(angle_pos) = sname.find('<') {
                &sname[..angle_pos]
            } else {
                sname.as_str()
            };
            if let Some(ir_struct) = self.structs.get(lookup_name)
                && ir_struct.fields.iter().any(|f| f.name == name)
            {
                self.push_expr(IRExpr::MemberAccess {
                    object: Box::new(IRExpr::Variable("self".to_string())),
                    member: name,
                });
                return;
            }
        }

        self.push_expr(IRExpr::Variable(name));
    }

    fn visit_path_access(&mut self, node: &PathAccess) {
        let full_name = node.get_full_name();
        let member = node.get_member().to_string();
        let enum_name = node
            .get_path()
            .last()
            .map(|p| p.split('<').next().unwrap_or(p).to_string())
            .unwrap_or_default();

        if !enum_name.is_empty()
            && self
                .variant_indices
                .contains_key(&(enum_name.clone(), member.clone()))
        {
            self.push_expr(IRExpr::Call {
                func: format!("{}::{}", enum_name, member),
                args: Vec::new(),
                generic_args: Vec::new(),
            });
            return;
        }

        self.push_expr(IRExpr::Variable(full_name));
    }

    fn visit_number_literal(&mut self, node: &NumberLiteral) {
        let v = node.get_value();
        // Use the source-level form to decide int vs float: a literal like
        // `3.0` stays float even though its value is integral, so it matches
        // float-typed parameters/returns. Plain `3` (no decimal point) is int.
        if node.is_float_literal() {
            self.push_expr(IRExpr::Literal(LitValue::Float(v)));
        } else {
            self.push_expr(IRExpr::Literal(LitValue::Int(node.get_int_value())));
        }
    }

    fn visit_string_literal(&mut self, node: &StringLiteral) {
        self.push_expr(IRExpr::Literal(LitValue::Str(node.get_value().to_string())));
    }

    fn visit_boolean_literal(&mut self, node: &BooleanLiteral) {
        self.push_expr(IRExpr::Literal(LitValue::Bool(node.get_value())));
    }

    fn visit_null_literal(&mut self, _node: &NullLiteral) {
        self.push_expr(IRExpr::Literal(LitValue::None));
    }

    fn visit_binary_expression(&mut self, node: &BinaryExpression) {
        let op = node.get_operator().to_string();
        if matches!(op.as_str(), "+" | "-" | "*") {
            let mut constant_overflow = None;
            if let (Some(left), Some(right)) = (node.get_left(), node.get_right()) {
                left.accept(self);
                let left_expr = self.pop_expr();
                right.accept(self);
                let right_expr = self.pop_expr();
                if let (
                    IRExpr::Literal(LitValue::Int(a)),
                    IRExpr::Literal(LitValue::Int(b)),
                ) = (&left_expr, &right_expr)
                {
                    let ai = *a as i128;
                    let bi = *b as i128;
                    let result = match op.as_str() {
                        "+" => ai + bi,
                        "-" => ai - bi,
                        "*" => ai * bi,
                        _ => 0,
                    };
                    if result < i64::MIN as i128 || result > i64::MAX as i128 {
                        constant_overflow = Some(());
                    }
                }
            }
            if constant_overflow.is_some() {
                self.push_expr(IRExpr::Call {
                    func: "panic".to_string(),
                    args: vec![IRExpr::Literal(LitValue::Str(
                        "integer overflow".to_string(),
                    ))],
                    generic_args: Vec::new(),
                });
                return;
            }
        }

        // 处理赋值
        if op == "=" || op == "+=" || op == "-=" || op == "*=" || op == "/=" {
            let right = node.get_right().unwrap();
            right.accept(self);
            let right_val = self.pop_expr();

            let left = node.get_left().unwrap();
            // Visit left once for the assignment target
            left.accept(self);
            let target = self.pop_expr();

            // For compound ops: x += y → x = x + y
            let value = if op == "=" {
                right_val
            } else {
                let real_op = &op[..1]; // "+=" → "+", "-=" → "-", etc.
                left.accept(self); // push left again as the value operand
                let left_val = self.pop_expr();
                // Convert to method call via trait
                let method = Self::operator_to_method(real_op);
                if let Some(method_name) = method {
                    IRExpr::MethodCall {
                        object: Box::new(left_val),
                        method: method_name.to_string(),
                        args: vec![right_val],
                        generic_args: Vec::new(),
                    }
                } else {
                    IRExpr::Binary {
                        op: real_op.to_string(),
                        left: Box::new(left_val),
                        right: Box::new(right_val),
                    }
                }
            };

            self.push_expr(IRExpr::Assignment {
                target: Box::new(target),
                value: Box::new(value),
            });
            return;
        }

        // 处理 && 和 || (短路求值)
        if op == "&&" || op == "||" {
            let left = node.get_left().unwrap();
            left.accept(self);
            let left_expr = self.pop_expr();

            let right = node.get_right().unwrap();
            right.accept(self);
            let right_expr = self.pop_expr();

            self.push_expr(IRExpr::Binary {
                op,
                left: Box::new(left_expr),
                right: Box::new(right_expr),
            });
            return;
        }

        // Operand expressions
        let left = node.get_left().unwrap();
        left.accept(self);
        let left_expr = self.pop_expr();

        let right = node.get_right().unwrap();
        right.accept(self);
        let right_expr = self.pop_expr();

        // Convert arithmetic/comparison operators to trait method calls
        let method = Self::operator_to_method(&op);
        if let Some(method_name) = method {
            // Binary op → MethodCall via trait (e.g. a + b → a.add(b))
            self.push_expr(IRExpr::MethodCall {
                object: Box::new(left_expr),
                method: method_name.to_string(),
                args: vec![right_expr],
                generic_args: Vec::new(),
            });
        } else {
            // Logical/bitwise operators: keep as Binary
            self.push_expr(IRExpr::Binary {
                op,
                left: Box::new(left_expr),
                right: Box::new(right_expr),
            });
        }
    }

    fn visit_unary_expression(&mut self, node: &UnaryExpression) {
        let op = node.get_operator().to_string();
        let operand = node.get_operand().unwrap();

        // `&name` is a function reference unless name resolves to a variable.
        if op == "&"
            && let Some(id) = operand.as_any().downcast_ref::<Identifier>()
        {
            let name = id.get_name();
            if !self.var_types.contains_key(name)
                && !self.globals.iter().any(|(global, _, _)| global == name)
            {
                self.push_expr(IRExpr::FuncRef(name.to_string()));
                return;
            }
        }

        operand.accept(self);
        let operand_expr = self.pop_expr();

        self.push_expr(IRExpr::Unary {
            op,
            operand: Box::new(operand_expr),
        });
    }

    fn visit_cast_expression(&mut self, node: &CastExpression) {
        let expr = node.get_expression().unwrap();
        expr.accept(self);
        let expr_expr = self.pop_expr();

        let target = self.ast_type_to_data_type(Some(node.get_target_type()));

        self.push_expr(IRExpr::Cast {
            expr: Box::new(expr_expr),
            target,
        });
    }

    fn visit_function_call(&mut self, node: &FunctionCall) {
        let callee = node.get_callee();
        let mut args = Vec::new();
        let generic_args = Vec::new();

        if let Some(arg_list) = node.get_arguments() {
            for arg in arg_list {
                arg.accept(self);
                let mut arg_expr = self.pop_expr();
                if let IRExpr::Variable(ref name) = arg_expr
                    && let Some((lname, caps)) = self.lambda_captures.get(name).cloned()
                {
                    arg_expr = IRExpr::Closure {
                        func: lname,
                        captures: caps
                            .iter()
                            .filter_map(|name| self.var_types.get(name).cloned().map(|ty| (name.clone(), ty)))
                            .collect(),
                    };
                } else if let IRExpr::FuncRef(ref name) = arg_expr {
                    arg_expr = IRExpr::Closure {
                        func: name.clone(),
                        captures: Vec::new(),
                    };
                }
                args.push(arg_expr);
            }
        }

        if let Some(callee_expr) = callee {
            // Lambda immediate invocation: lambda(params): ret { body }(args)
            // Compile the lambda into an anonymous function and emit a call
            // to it, prepending captured variables as leading arguments.
            if let Some(lambda) = callee_expr.as_any().downcast_ref::<Lambda>() {
                let (func_name, captured) = self.compile_lambda_function(lambda);
                let mut full_args: Vec<IRExpr> = captured
                    .iter()
                    .map(|(n, _)| IRExpr::Variable(n.clone()))
                    .collect();
                full_args.extend(args);
                self.push_expr(IRExpr::Call {
                    func: func_name,
                    args: full_args,
                    generic_args,
                });
                return;
            }

            // 检查是否是方法调用 (obj.method)
            if let Some(member) = callee_expr.as_any().downcast_ref::<MemberAccess>() {
                let obj = member.get_object().unwrap();
                obj.accept(self);
                let object = self.pop_expr();
                let method = member.get_member().to_string();

                self.push_expr(IRExpr::MethodCall {
                    object: Box::new(object),
                    method,
                    args,
                    generic_args,
                });
                return;
            }

            // 命名空间路径调用 (::): std::io::println(args)
            if let Some(path_access) = callee_expr.as_any().downcast_ref::<PathAccess>() {
                let func_name = path_access.get_full_name();

                // Try #[expand] compile-time evaluation for qualified calls.
                // Check both the full name (e.g. "mymodule::my_func") and
                // the short member name (e.g. "my_func").
                let member_name = path_access.get_member();
                if let Some(val) = self
                    .try_expand_call(&func_name, &args)
                    .or_else(|| self.try_expand_call(member_name, &args))
                {
                    // Literal constant folding (all-args-literal path).
                    self.push_expr(IRExpr::Literal(val));
                    return;
                }
                // AST-level macro expansion: substitute argument expressions
                // into the macro body (works for non-literal arguments too).
                if let Some(expanded) = self
                    .try_expand_call_ast(&func_name, &args)
                    .or_else(|| self.try_expand_call_ast(member_name, &args))
                {
                    self.push_expr(expanded);
                    return;
                }

                self.push_expr(IRExpr::Call {
                    func: func_name,
                    args,
                    generic_args,
                });
                return;
            }

            // 普通函数调用
            if let Some(id) = callee_expr.as_any().downcast_ref::<Identifier>() {
                let func_name = id.get_name().to_string();

                // Try #[expand] compile-time evaluation (literal fold).
                if let Some(val) = self.try_expand_call(&func_name, &args) {
                    self.push_expr(IRExpr::Literal(val));
                    return;
                }
                // AST-level macro expansion — substitutes the argument
                // expressions into the macro body. `add(x, y)` → `x + y`.
                if let Some(expanded) = self.try_expand_call_ast(&func_name, &args) {
                    self.push_expr(expanded);
                    return;
                }

                // 检查是否是结构体构造函数
                if self.structs.contains_key(&func_name) {
                    // 结构体字面量
                    let mut fields = Vec::new();
                    if let Some(struct_def) = self.structs.get(&func_name) {
                        for (i, field) in struct_def.fields.iter().enumerate() {
                            if i < args.len() {
                                fields.push((field.name.clone(), args[i].clone()));
                            }
                        }
                    }
                    self.push_expr(IRExpr::StructLiteral {
                        name: func_name,
                        fields,
                    });
                    return;
                }

                // If the name is a local variable / parameter (not a known
                // function), treat it as an indirect call through a function
                // pointer. This supports higher-order functions where a
                // `func(...)` parameter is called inside the body.
                if let Some((lname, caps)) = self.lambda_captures.get(&func_name).cloned() {
                    let mut full_args: Vec<IRExpr> = caps
                        .iter()
                        .map(|n| IRExpr::Variable(n.clone()))
                        .collect();
                    full_args.extend(args);
                    self.push_expr(IRExpr::Call {
                        func: lname,
                        args: full_args,
                        generic_args,
                    });
                    return;
                }
                if self.var_types.contains_key(&func_name) {
                    self.push_expr(IRExpr::IndirectCall {
                        callee: Box::new(IRExpr::Variable(func_name)),
                        args,
                    });
                    return;
                }

                self.push_expr(IRExpr::Call {
                    func: func_name,
                    args,
                    generic_args,
                });
                return;
            }
        }

        self.push_expr(IRExpr::Call {
            func: "unknown".to_string(),
            args,
            generic_args,
        });
    }

    fn visit_member_access(&mut self, node: &MemberAccess) {
        let obj = node.get_object().unwrap();
        obj.accept(self);
        let object = self.pop_expr();
        let member = node.get_member().to_string();

        self.push_expr(IRExpr::MemberAccess {
            object: Box::new(object),
            member,
        });
    }

    fn visit_array_index(&mut self, node: &ArrayIndex) {
        let array = node.get_array().unwrap();
        array.accept(self);
        let array_expr = self.pop_expr();

        let index = node.get_index().unwrap();
        index.accept(self);
        let index_expr = self.pop_expr();

        self.push_expr(IRExpr::ArrayIndex {
            array: Box::new(array_expr),
            index: Box::new(index_expr),
        });
    }

    fn visit_array_literal(&mut self, node: &ArrayLiteral) {
        let mut elements = Vec::new();
        for elem in node.get_elements() {
            elem.accept(self);
            let mut expr = self.pop_expr();
            if let IRExpr::Variable(ref name) = expr
                && self.ir.functions.iter().any(|function| function.name == *name)
            {
                expr = IRExpr::Closure {
                    func: name.clone(),
                    captures: Vec::new(),
                };
            }
            elements.push(expr);
        }
        if node.is_tuple() {
            self.push_expr(IRExpr::TupleLiteral(elements));
        } else {
            self.push_expr(IRExpr::ArrayLiteral(elements));
        }
    }

    fn visit_struct_literal(&mut self, node: &StructLiteral) {
        let name = node.get_type_name().to_string();
        let mut fields = Vec::new();

        for field in node.get_fields() {
            match field {
                StructFieldInit::Named { name: fname, value } => {
                    value.accept(self);
                    fields.push((fname.clone(), self.pop_expr()));
                }
                StructFieldInit::Positional(value) => {
                    value.accept(self);
                    fields.push((format!("_{}", fields.len()), self.pop_expr()));
                }
            }
        }

        self.push_expr(IRExpr::StructLiteral { name, fields });
    }

    fn visit_match_expression(&mut self, node: &MatchExpression) {
        // 1. Evaluate scrutinee
        let scrutinee = if let Some(scrut) = node.get_scrutinee() {
            scrut.accept(self);
            self.pop_expr()
        } else {
            IRExpr::None
        };

        let arms = node.get_arms();
        if arms.is_empty() {
            self.push_expr(IRExpr::None);
            return;
        }

        // 2. Evaluate the scrutinee once; arm conditions may otherwise repeat
        // side-effecting calls such as socket bind/connect.
        let scrutinee_type = self.infer_expr_type(&scrutinee);
        let scrutinee_name = format!("__match_value_{}", self.tmp_counter);
        self.tmp_counter += 1;
        self.current_block.push(IRStmt::Declaration {
            name: scrutinee_name.clone(),
            ty: scrutinee_type.clone(),
            init: Some(scrutinee),
        });
        self.var_types
            .insert(scrutinee_name.clone(), scrutinee_type.clone());
        let scrutinee = IRExpr::Variable(scrutinee_name);

        // 3. Create temp variable for match result
        let tmp_name = format!("__match_result_{}", self.tmp_counter);
        self.tmp_counter += 1;

        // 3a. Lower every arm body first.  Each arm's tail value is collected
        // here so the result type can be inferred from the arms instead of
        // being forced to `Int` (which made string results print as integers).
        // Only simple scalar types are inferred; aggregate/enum arms stay in
        // the machine-word representation used by the backend.
        let mut arm_blocks: Vec<(IRExpr, IRBlock)> = Vec::with_capacity(arms.len());
        let mut arm_types: Vec<DataType> = Vec::new();

        for arm in arms.iter() {
            let cond = self.build_match_condition(&scrutinee, &arm.pattern);
            let mut then_block = IRBlock {
                statements: Vec::new(),
            };

            if let Some(body) = &arm.body {
                let mut sub_builder = IRBuilder::new();
                sub_builder.generic_stack = self.generic_stack.clone();
                sub_builder.structs = self.structs.clone();
                sub_builder.variant_indices = self.variant_indices.clone();
                sub_builder.enum_payload_types = self.enum_payload_types.clone();
                sub_builder.enum_generic_params = self.enum_generic_params.clone();
                sub_builder.methods = self.methods.clone();
                sub_builder.var_types = self.var_types.clone();
                sub_builder.drop_types = self.drop_types.clone();
                sub_builder.block_depth = 2;

                if let MatchPattern::EnumVariant {
                    enum_name,
                    variant_name,
                    payloads,
                    ..
                } = &arm.pattern
                {
                    let enum_name = if enum_name.is_empty() {
                        match &scrutinee_type {
                            DataType::Struct(name) => {
                                name.split('<').next().unwrap_or(name).to_string()
                            }
                            _ => String::new(),
                        }
                    } else {
                        enum_name.split('<').next().unwrap_or(enum_name).to_string()
                    };
                    for (payload_index, payload) in payloads.iter().enumerate() {
                        let MatchPattern::Variable(bind_name) = payload else {
                            continue;
                        };
                        let binding_type = self.enum_payload_type(
                            &scrutinee_type,
                            &enum_name,
                            variant_name,
                            payload_index,
                        );
                        let field = IRExpr::MemberAccess {
                            object: Box::new(scrutinee.clone()),
                            member: format!("_{}", payload_index),
                        };
                        let init = if binding_type == DataType::Float {
                            IRExpr::Bitcast {
                                expr: Box::new(field),
                                target: DataType::Float,
                            }
                        } else {
                            field
                        };
                        sub_builder.current_block.push(IRStmt::Declaration {
                            name: bind_name.clone(),
                            ty: binding_type.clone(),
                            init: Some(init),
                        });
                        sub_builder
                            .var_types
                            .insert(bind_name.clone(), binding_type);
                    }
                }

                if let Some(block_node) = body.as_any().downcast_ref::<Block>() {
                    for stmt in block_node.get_statements() {
                        stmt.accept(&mut sub_builder);
                    }
                } else {
                    body.accept(&mut sub_builder);
                }

                // Extract the result value from the last statement in the
                // sub-builder's current_block.  ExpressionStatements store
                // values in current_block (not on expr_stack), so we need to
                // look at the last statement to get the arm's result.
                if let Some(last_stmt) = sub_builder.current_block.last() {
                    let tail = match last_stmt {
                        IRStmt::Expression(expr) => Some(expr.clone()),
                        IRStmt::Return(Some(expr)) => Some(expr.clone()),
                        _ => None,
                    };
                    if let Some(tail) = tail {
                        arm_types.push(sub_builder.infer_expr_type(&tail));
                    }
                }
                then_block.statements.extend(sub_builder.current_block);
            }

            arm_blocks.push((cond, then_block));
        }

        // 3b. Choose the result type: a common scalar type shared by all arms
        // (e.g. every arm yields `str`, `float`, or `bool`).  Anything else
        // keeps the machine-word (`Int`) representation.
        let result_type = match arm_types.first() {
            Some(first)
                if !arm_types.is_empty()
                    && matches!(
                        first,
                        DataType::Str | DataType::Bool | DataType::Byte | DataType::Float
                    )
                    && arm_types.iter().all(|ty| ty == first) =>
            {
                first.clone()
            }
            _ => DataType::Int,
        };

        // 3c. Declare and initialize the temp variable now that its type is
        // known.
        let default_init = match result_type {
            DataType::Str => IRExpr::Literal(LitValue::Str(String::new())),
            DataType::Bool | DataType::Byte => IRExpr::Literal(LitValue::Bool(false)),
            DataType::Float => IRExpr::Literal(LitValue::Float(0.0)),
            _ => IRExpr::Literal(LitValue::Int(0)),
        };
        self.current_block.push(IRStmt::Declaration {
            name: tmp_name.clone(),
            ty: result_type.clone(),
            init: Some(default_init),
        });
        self.var_types.insert(tmp_name.clone(), result_type.clone());

        // 3d. Rewrite each arm's tail value into an assignment to the temp
        // variable, then build the if-else chain (iterating arms from back to
        // front so the first arm ends up outermost).
        // When no arm is a catch-all (`_` or a binding), an unmatched value
        // would otherwise leave the result at its default value.  Emit a
        // runtime panic in the innermost else branch instead of silently
        // returning garbage.
        let has_catch_all = arms.iter().any(|arm| {
            matches!(
                arm.pattern,
                MatchPattern::Wildcard | MatchPattern::Variable(_)
            )
        });
        let mut else_block = None;
        for (arm_index, (cond, mut then_block)) in arm_blocks.into_iter().rev().enumerate() {
            if !has_catch_all && arm_index == 0 {
                else_block = Some(IRBlock {
                    statements: vec![IRStmt::Expression(IRExpr::Call {
                        func: "panic".to_string(),
                        args: vec![IRExpr::Literal(LitValue::Str(
                            "match: unmatched value".to_string(),
                        ))],
                        generic_args: Vec::new(),
                    })],
                });
            }
            if let Some(last_stmt) = then_block.statements.last_mut() {
                match last_stmt {
                    IRStmt::Expression(expr) | IRStmt::Return(Some(expr)) => {
                        let value = expr.clone();
                        *last_stmt = IRStmt::Assignment {
                            target: IRExpr::Variable(tmp_name.clone()),
                            value,
                        };
                    }
                    _ => {}
                }
            }

            let if_stmt = IRStmt::If {
                cond,
                then_block,
                else_block: else_block.take(),
            };
            let mut block = IRBlock {
                statements: Vec::new(),
            };
            block.statements.push(if_stmt);
            else_block = Some(block);
        }

        // 4. Insert the if-else chain
        if let Some(final_block) = else_block {
            self.current_block.extend(final_block.statements);
        }

        // 5. Generate a Return statement so the sub-builder logic can extract the result
        self.current_block
            .push(IRStmt::Return(Some(IRExpr::Variable(tmp_name))));
    }

    fn visit_try_operator(&mut self, node: &TryOperator) {
        if let Some(inner) = node.get_inner() {
            inner.accept(self);
            let inner_expr = self.pop_expr();
            let inner_type = self.infer_expr_type(&inner_expr);

            let tmp_name = format!("__try_tmp_{}", self.tmp_counter);
            self.tmp_counter += 1;

            self.current_block.push(IRStmt::Declaration {
                name: tmp_name.clone(),
                ty: inner_type.clone(),
                init: Some(inner_expr),
            });
            self.var_types.insert(tmp_name.clone(), inner_type);

            let tmp = IRExpr::Variable(tmp_name.clone());
            let cond = IRExpr::MethodCall {
                object: Box::new(tmp.clone()),
                method: "is_residual".to_string(),
                args: Vec::new(),
                generic_args: Vec::new(),
            };

            let mut then_block = IRBlock {
                statements: Vec::new(),
            };
            then_block
                .statements
                .push(IRStmt::Return(Some(IRExpr::Variable(tmp_name.clone()))));

            self.current_block.push(IRStmt::If {
                cond,
                then_block,
                else_block: None,
            });

            self.push_expr(IRExpr::MethodCall {
                object: Box::new(tmp),
                method: "into_output".to_string(),
                args: Vec::new(),
                generic_args: Vec::new(),
            });
        } else {
            self.push_expr(IRExpr::None);
        }
    }

    fn visit_range_expression(&mut self, node: &RangeExpression) {
        let mut args = Vec::new();
        for arg in node.get_arguments() {
            arg.accept(self);
            args.push(self.pop_expr());
        }
        // Range 被转换为 range::new 调用
        self.push_expr(IRExpr::Call {
            func: "range::new".to_string(),
            args,
            generic_args: Vec::new(),
        });
    }

    fn visit_grouped_expression(&mut self, node: &GroupedExpression) {
        if let Some(expr) = node.get_expression() {
            expr.accept(self);
            // 分组表达式直接传递内部表达式
        } else {
            self.push_expr(IRExpr::None);
        }
    }

    fn visit_format_string(&mut self, node: &FormatString) {
        // 格式字符串转换为字符串拼接
        let template = node.get_value();
        let vars = node.get_variables();

        if vars.is_empty() {
            self.push_expr(IRExpr::Literal(LitValue::Str(template.to_string())));
            return;
        }

        // 构建字符串拼接表达式
        let mut expr = IRExpr::Literal(LitValue::Str(String::new()));
        let mut last_pos = 0;
        let template_bytes = template.as_bytes();

        for var in vars {
            let pos = var.pos_in_value as usize;
            // 添加字面量部分
            if pos > last_pos {
                let lit = &template[last_pos..pos];
                expr = IRExpr::Binary {
                    op: "+".to_string(),
                    left: Box::new(expr),
                    right: Box::new(IRExpr::Literal(LitValue::Str(lit.to_string()))),
                };
            }
            // 添加变量部分
            if let Some(ref value) = var.value {
                // Visit the embedded expression with the *current* builder so
                // that `#[expand]` macros (stored in `self.expand_functions`)
                // are inlined here too. A fresh `IRBuilder::new()` would have
                // an empty macro table, so `@"{add(x, y)}"` inside a format
                // string would emit a runtime call instead of the inlined body.
                value.accept(self);
                let var_expr = self.pop_expr();
                expr = IRExpr::Binary {
                    op: "+".to_string(),
                    left: Box::new(expr),
                    right: Box::new(var_expr),
                };
            }
            last_pos = pos + 1; // 跳过 {
            // 找到 }
            let mut depth = 0;
            let mut i = pos;
            while i < template_bytes.len() {
                if template_bytes[i] == b'{' {
                    depth += 1;
                } else if template_bytes[i] == b'}' {
                    depth -= 1;
                    if depth == 0 {
                        last_pos = i + 1;
                        break;
                    }
                }
                i += 1;
            }
        }

        // 添加剩余字面量
        if last_pos < template.len() {
            let lit = &template[last_pos..];
            expr = IRExpr::Binary {
                op: "+".to_string(),
                left: Box::new(expr),
                right: Box::new(IRExpr::Literal(LitValue::Str(lit.to_string()))),
            };
        }

        self.push_expr(expr);
    }

    // ==================== Lambda ====================

    fn visit_lambda(&mut self, node: &Lambda) {
        // A standalone lambda (used as an argument, stored in a var, etc.)
        // is compiled into an anonymous function and its address is yielded
        // as a FuncRef so it can be passed to higher-order functions.
        let (name, captured) = self.compile_lambda_function(node);
        self.last_lambda = Some((
            name.clone(),
            captured.iter().map(|(n, _)| n.clone()).collect(),
        ));
        self.push_expr(IRExpr::FuncRef(name));
    }

    // ==================== Stub visitors ====================

    fn visit_ast_node(&mut self, _node: &dyn AstNode) {}
    fn visit_statement(&mut self, _node: &dyn Statement) {}
    fn visit_expression(&mut self, _node: &dyn Expression) {}
    fn visit_parameter(&mut self, _node: &Parameter) {}
    fn visit_basic_type(&mut self, _node: &BasicType) {}
    fn visit_type(&mut self, _node: &dyn Type) {}
    fn visit_pointer_type(&mut self, _node: &PointerType) {}
    fn visit_array_type(&mut self, _node: &ArrayType) {}
    fn visit_for_statement(&mut self, node: &ForStatement) {
        if node.source_line() > 0 {
            self.current_block
                .push(IRStmt::DebugLocation(node.source_line()));
        }
        let vars = node.get_loop_variables().clone();
        if !vars.is_empty()
            && let Some(iterable) = node.get_iterable()
        {
            iterable.accept(self);
            let iter_expr = self.pop_expr();
            let mut body = if let Some(b) = node.get_body() {
                let saved = std::mem::take(&mut self.current_block);
                b.accept(self);
                IRBlock {
                    statements: std::mem::replace(&mut self.current_block, saved),
                }
            } else {
                IRBlock { statements: vec![] }
            };
            if node.source_line() > 0 {
                body.statements
                    .insert(0, IRStmt::DebugLocation(node.source_line()));
            }
            self.current_block.push(IRStmt::For {
                vars,
                iterable: iter_expr,
                body,
            });
        }
    }
    fn visit_import_statement(&mut self, _node: &ImportStatement) {}
    fn visit_from_import_statement(&mut self, _node: &FromImportStatement) {}
    fn visit_export_statement(&mut self, _node: &ExportStatement) {}
}

/// Whether an IR expression references the given variable name (at any depth).
fn expr_mentions_var(expr: &IRExpr, name: &str) -> bool {
    match expr {
        IRExpr::Variable(n) => n == name,
        IRExpr::Binary { left, right, .. } => {
            expr_mentions_var(left, name) || expr_mentions_var(right, name)
        }
        IRExpr::Unary { operand, .. } => expr_mentions_var(operand, name),
        IRExpr::Call { args, .. } => args.iter().any(|a| expr_mentions_var(a, name)),
        IRExpr::MethodCall { object, args, .. } => {
            expr_mentions_var(object, name) || args.iter().any(|a| expr_mentions_var(a, name))
        }
        IRExpr::MemberAccess { object, .. } => expr_mentions_var(object, name),
        IRExpr::ArrayIndex { array, index } => {
            expr_mentions_var(array, name) || expr_mentions_var(index, name)
        }
        IRExpr::ArrayLiteral(items) | IRExpr::TupleLiteral(items) => {
            items.iter().any(|a| expr_mentions_var(a, name))
        }
        IRExpr::StructLiteral { fields, .. } => {
            fields.iter().any(|(_, v)| expr_mentions_var(v, name))
        }
        IRExpr::Cast { expr, .. } | IRExpr::Bitcast { expr, .. } => expr_mentions_var(expr, name),
        IRExpr::Assignment { target, value } => {
            expr_mentions_var(target, name) || expr_mentions_var(value, name)
        }
        IRExpr::IndirectCall { callee, args } => {
            expr_mentions_var(callee, name) || args.iter().any(|a| expr_mentions_var(a, name))
        }
        IRExpr::Closure { captures, .. } => captures.iter().any(|(n, _)| n == name),
        IRExpr::Literal(_) | IRExpr::FuncRef(_) | IRExpr::None => false,
    }
}

// ==================== 自由变量收集器（Lambda 捕获分析） ====================

/// Walk a block and collect free variable names (identifiers not bound by
/// `bound` or by inner declarations). Results are appended to `free` in
/// first-use order without duplicates.
fn collect_free_vars_from_block(
    block: &Block,
    bound: &mut HashSet<String>,
    free: &mut Vec<String>,
) {
    // Inner block scope: local declarations only shadow within this block,
    // so clone the bound set so siblings don't see each other's locals.
    let mut local_bound = bound.clone();
    for stmt in block.get_statements() {
        collect_free_vars_from_stmt(stmt.as_ref(), &mut local_bound, free);
    }
}

fn collect_free_vars_from_stmt(
    stmt: &dyn Statement,
    bound: &mut HashSet<String>,
    free: &mut Vec<String>,
) {
    let any = stmt.as_any();
    if let Some(decl) = any.downcast_ref::<Declaration>() {
        if let Some(init) = decl.get_initializer() {
            collect_free_vars_from_expr(init, bound, free);
        }
        bound.insert(decl.get_name().to_string());
        return;
    }
    if let Some(block) = any.downcast_ref::<Block>() {
        collect_free_vars_from_block(block, bound, free);
        return;
    }
    if let Some(expr_stmt) = any.downcast_ref::<ExpressionStatement>() {
        if let Some(e) = expr_stmt.get_expression() {
            collect_free_vars_from_expr(e, bound, free);
        }
        return;
    }
    if let Some(ret) = any.downcast_ref::<ReturnStatement>() {
        if let Some(v) = ret.get_value() {
            collect_free_vars_from_expr(v, bound, free);
        }
        return;
    }
    if let Some(if_stmt) = any.downcast_ref::<IfStatement>() {
        if let Some(c) = if_stmt.get_condition() {
            collect_free_vars_from_expr(c, bound, free);
        }
        if let Some(t) = if_stmt.get_then_branch() {
            collect_free_vars_from_stmt(t, bound, free);
        }
        if let Some(e) = if_stmt.get_else_branch() {
            collect_free_vars_from_stmt(e, bound, free);
        }
        return;
    }
    if let Some(while_stmt) = any.downcast_ref::<WhileStatement>() {
        if let Some(c) = while_stmt.get_condition() {
            collect_free_vars_from_expr(c, bound, free);
        }
        if let Some(b) = while_stmt.get_body() {
            collect_free_vars_from_stmt(b, bound, free);
        }
        return;
    }
    if let Some(for_stmt) = any.downcast_ref::<ForStatement>() {
        if let Some(it) = for_stmt.get_iterable() {
            collect_free_vars_from_expr(it, bound, free);
        }
        for v in for_stmt.get_loop_variables() {
            bound.insert(v.clone());
        }
        if let Some(b) = for_stmt.get_body() {
            let mut local = bound.clone();
            collect_free_vars_from_block(b, &mut local, free);
        }
        return;
    }
    // MatchExpression is both Statement and Expression.
    if let Some(m) = any.downcast_ref::<MatchExpression>() {
        collect_free_vars_from_expr(m.as_expression(), bound, free);
    }
}

fn collect_free_vars_from_expr(
    expr: &dyn Expression,
    bound: &HashSet<String>,
    free: &mut Vec<String>,
) {
    let any = expr.as_any();
    if let Some(id) = any.downcast_ref::<Identifier>() {
        let name = id.get_name();
        if !bound.contains(name) && !free.iter().any(|n| n == name) {
            free.push(name.to_string());
        }
        return;
    }
    if let Some(bin) = any.downcast_ref::<BinaryExpression>() {
        if let Some(l) = bin.get_left() {
            collect_free_vars_from_expr(l, bound, free);
        }
        if let Some(r) = bin.get_right() {
            collect_free_vars_from_expr(r, bound, free);
        }
        return;
    }
    if let Some(un) = any.downcast_ref::<UnaryExpression>() {
        if let Some(o) = un.get_operand() {
            collect_free_vars_from_expr(o, bound, free);
        }
        return;
    }
    if let Some(cast) = any.downcast_ref::<CastExpression>() {
        if let Some(e) = cast.get_expression() {
            collect_free_vars_from_expr(e, bound, free);
        }
        return;
    }
    if let Some(call) = any.downcast_ref::<FunctionCall>() {
        if let Some(c) = call.get_callee() {
            // A bare Identifier callee is a function name, not a variable
            // reference — skip it so we don't falsely "capture" function names.
            if c.as_any().downcast_ref::<Identifier>().is_none() {
                collect_free_vars_from_expr(c, bound, free);
            }
        }
        if let Some(args) = call.get_arguments() {
            for a in args {
                collect_free_vars_from_expr(a.as_ref(), bound, free);
            }
        }
        return;
    }
    if let Some(mem) = any.downcast_ref::<MemberAccess>() {
        if let Some(o) = mem.get_object() {
            collect_free_vars_from_expr(o, bound, free);
        }
        return;
    }
    if let Some(arr) = any.downcast_ref::<ArrayIndex>() {
        if let Some(a) = arr.get_array() {
            collect_free_vars_from_expr(a, bound, free);
        }
        if let Some(i) = arr.get_index() {
            collect_free_vars_from_expr(i, bound, free);
        }
        return;
    }
    if let Some(grp) = any.downcast_ref::<GroupedExpression>() {
        if let Some(e) = grp.get_expression() {
            collect_free_vars_from_expr(e, bound, free);
        }
        return;
    }
    if let Some(arr_lit) = any.downcast_ref::<ArrayLiteral>() {
        for e in arr_lit.get_elements() {
            collect_free_vars_from_expr(e.as_ref(), bound, free);
        }
        return;
    }
    if let Some(struct_lit) = any.downcast_ref::<StructLiteral>() {
        for f in struct_lit.get_fields() {
            match f {
                StructFieldInit::Named { value, .. } => {
                    collect_free_vars_from_expr(value.as_ref(), bound, free);
                }
                StructFieldInit::Positional(e) => {
                    collect_free_vars_from_expr(e.as_ref(), bound, free);
                }
            }
        }
        return;
    }
    if let Some(rng) = any.downcast_ref::<RangeExpression>() {
        for a in rng.get_arguments() {
            collect_free_vars_from_expr(a.as_ref(), bound, free);
        }
        return;
    }
    if let Some(try_op) = any.downcast_ref::<TryOperator>() {
        if let Some(e) = try_op.get_inner() {
            collect_free_vars_from_expr(e, bound, free);
        }
        return;
    }
    if let Some(fmt) = any.downcast_ref::<FormatString>() {
        for v in fmt.get_variables() {
            // VariablePosition.value holds the expression referencing the interpolated value.
            if let Some(e) = v.value.as_ref() {
                collect_free_vars_from_expr(e.as_ref(), bound, free);
            }
        }
        return;
    }
    if let Some(m) = any.downcast_ref::<MatchExpression>() {
        if let Some(s) = m.get_scrutinee() {
            collect_free_vars_from_expr(s, bound, free);
        }
        for arm in m.get_arms() {
            // Variable patterns bind a name, so add it to a local bound set.
            let mut arm_bound = bound.clone();
            if let MatchPattern::Variable(name) = &arm.pattern {
                arm_bound.insert(name.clone());
            }
            if let Some(body) = &arm.body {
                collect_free_vars_from_stmt(body.as_ref(), &mut arm_bound, free);
            }
        }
        return;
    }
    // Lambda inside a lambda: nested captures are not tracked here (the inner
    // lambda would be compiled separately and capture from this lambda's
    // scope). Skip its internals to avoid false captures.
    if any.downcast_ref::<Lambda>().is_some() {}
    // Literals (Number, String, Boolean, Null), PathAccess: no variable refs.
}

// ==================== Attribute decorators ====================

/// The attribute marking a function as an attribute handler: applying
/// `#[handler_name(args)]` to a function wraps every call of it in
/// `handler_name(args, &original, ...call_args)`.
const ATTR_HANDLER_MARKER: &str = "attr";

/// Snapshot of a `#[attr]`-declared handler: the parameter types it expects
/// and its return type.
struct HandlerInfo {
    params: Vec<DataType>,
    return_type: DataType,
}

/// One applied decorator attribute: its handler name and the argument
/// values written inside `#[...]` (in source order).
struct AppliedAttr {
    name: String,
    arg_values: Vec<String>,
}

/// The attribute-argument values of an applied attribute, in source order:
/// positional values first (the primary value among them), then named
/// argument values. The keys of named arguments are documentation only.
fn attr_arg_values(attr: &Attribute) -> Vec<String> {
    let mut args = attr.values.clone();
    args.extend(attr.named.iter().map(|(_, value)| value.clone()));
    args
}

/// One attribute argument as an IR expression, typed by the handler
/// parameter that will receive it.
fn attr_arg_expr(
    value: &str,
    param_ty: &DataType,
    owner: &str,
    attr: &str,
) -> Result<IRExpr, String> {
    match param_ty {
        DataType::Str => Ok(IRExpr::Literal(LitValue::Str(value.to_string()))),
        DataType::Int => value
            .parse::<i64>()
            .map(LitValue::Int)
            .map(IRExpr::Literal)
            .map_err(|_| {
                format!(
                    "attribute `{}` on `{}`: `{}` is not a valid integer argument",
                    attr, owner, value
                )
            }),
        DataType::Bool => match value {
            "true" => Ok(IRExpr::Literal(LitValue::Bool(true))),
            "false" => Ok(IRExpr::Literal(LitValue::Bool(false))),
            other => Err(format!(
                "attribute `{}` on `{}`: `{}` is not a valid bool argument",
                attr, owner, other
            )),
        },
        other => Err(format!(
            "attribute `{}` on `{}`: handler arguments of type {} are not supported (use str, int, or bool)",
            attr, owner, other
        )),
    }
}

/// Apply runtime decorators declared with `#[attr]`.
///
/// For every function carrying `#[handler(args)]` where `handler` is a
/// function marked `#[attr]`, the original function is renamed to
/// `__attr_orig_<name>` and a wrapper with the original name is synthesized:
/// every call to the decorated function flows through the handler, which
/// receives the attribute arguments, a pointer to the original function, and
/// the call arguments (Python decorator semantics, flattened).
///
/// Multiple decorators on one function compose in source order — the last
/// applied attribute becomes the outermost wrapper and keeps the public
/// name, so all existing call sites resolve to it. Recursion inside the
/// original body resolves to the public (decorated) name, matching Python.
pub fn apply_attribute_decorators(ir: &mut GobolIR) -> Result<(), String> {
    // Handlers declared in this program: `#[attr] func name(...)`.
    let mut handlers: HashMap<String, HandlerInfo> = HashMap::new();
    for func in &ir.functions {
        if Attribute::has_attr(&func.attributes, ATTR_HANDLER_MARKER) {
            handlers.insert(
                func.name.clone(),
                HandlerInfo {
                    params: func.params.iter().map(|p| p.ty.clone()).collect(),
                    return_type: func.return_type.clone(),
                },
            );
        }
    }

    // Functions to decorate: (index, applied attrs in source order).
    let mut jobs: Vec<(usize, Vec<AppliedAttr>)> = Vec::new();
    for (idx, func) in ir.functions.iter().enumerate() {
        let decorated: Vec<AppliedAttr> = func
            .attributes
            .iter()
            .filter(|attr| attr.name != ATTR_HANDLER_MARKER && handlers.contains_key(&attr.name))
            .map(|attr| AppliedAttr {
                name: attr.name.clone(),
                arg_values: attr_arg_values(attr),
            })
            .collect();
        if !decorated.is_empty() {
            jobs.push((idx, decorated));
        }
    }
    if jobs.is_empty() {
        return Ok(());
    }

    for (idx, attrs) in jobs {
        let func = &ir.functions[idx];
        if func.is_main {
            return Err("the entry point (main) cannot be decorated".to_string());
        }
        if func.body.is_none() {
            return Err(format!(
                "extern function `{}` cannot be decorated",
                func.name
            ));
        }
        if func.is_variadic {
            return Err(format!(
                "variadic function `{}` cannot be decorated",
                func.name
            ));
        }

        // Synthesize one wrapper per applied handler, processing in reverse
        // source order so the first handler ends up outermost.
        let orig_name = format!("__attr_orig_{}", func.name);
        let mut current_target = orig_name.clone();
        let mut synthesized: Vec<IRFunction> = Vec::new();
        for (position, attr) in attrs.iter().enumerate().rev() {
            let handler = &handlers[&attr.name];
            let outermost = position == 0;
            let wrapper_name = if outermost {
                func.name.clone()
            } else {
                format!("__attr_wrap_{}_{}", attr.name, func.name)
            };

            // Locate the handler parameter that receives the wrapped
            // function: the first one whose type matches the decorated
            // function's signature exactly. Parameters before it carry the
            // attribute arguments; parameters after it receive the forwarded
            // call arguments.
            let expected_fn = DataType::Function {
                parameters: func.params.iter().map(|p| p.ty.clone()).collect(),
                return_type: Box::new(func.return_type.clone()),
            };
            let wrap_index = handler
                .params
                .iter()
                .position(|p| *p == expected_fn)
                .ok_or_else(|| {
                    format!(
                        "attribute handler `{}` has no parameter of type {} to receive `{}`",
                        attr.name, expected_fn, func.name
                    )
                })?;
            if wrap_index != attr.arg_values.len() {
                return Err(format!(
                    "attribute handler `{}` takes {} attribute argument(s) before the wrapped function but `#{}` on `{}` supplies {}",
                    attr.name,
                    wrap_index,
                    attr.name,
                    func.name,
                    attr.arg_values.len()
                ));
            }
            let forwarded = &handler.params[wrap_index + 1..];
            let forwarded_types: Vec<DataType> = forwarded.to_vec();
            let orig_types: Vec<DataType> = func.params.iter().map(|p| p.ty.clone()).collect();
            if forwarded_types != orig_types {
                return Err(format!(
                    "attribute handler `{}` must forward the call arguments of `{}` after the wrapped-function parameter",
                    attr.name, func.name
                ));
            }
            if handler.return_type != func.return_type {
                return Err(format!(
                    "attribute handler `{}` returns {} but `{}` returns {}",
                    attr.name, handler.return_type, func.name, func.return_type
                ));
            }

            // Attribute arguments typed by the handler's leading parameters.
            let mut call_args: Vec<IRExpr> = Vec::new();
            for (i, value) in attr.arg_values.iter().enumerate() {
                let param_ty = &handler.params[i];
                call_args.push(attr_arg_expr(value, param_ty, &func.name, &attr.name)?);
            }

            // The wrapped function reference, then the forwarded call args.
            call_args.push(IRExpr::FuncRef(current_target.clone()));
            for param in &func.params {
                call_args.push(IRExpr::Variable(param.name.clone()));
            }

            synthesized.push(IRFunction {
                name: wrapper_name.clone(),
                generic_params: Vec::new(),
                generic_bounds: Vec::new(),
                params: func.params.clone(),
                return_type: func.return_type.clone(),
                body: Some(IRBlock {
                    statements: vec![IRStmt::Return(Some(IRExpr::Call {
                        func: attr.name.clone(),
                        args: call_args,
                        generic_args: Vec::new(),
                    }))],
                }),
                is_main: false,
                is_method: false,
                struct_name: None,
                attributes: Vec::new(),
                is_variadic: false,
            });

            current_target = wrapper_name;
        }

        ir.functions[idx].name = orig_name;
        ir.functions.extend(synthesized);
    }
    Ok(())
}

// ==================== 单态化器（Monomorphizer） ====================

/// 单态化器：把「顶层泛型函数」实例化成针对具体类型的普通函数，并把所有
/// 调用点改写为对应实例，从而让用户自定义泛型函数（如 `identity<T>`）在
/// 生成的机器码中正常工作。
///
/// 范围约定：
/// - 只处理顶层（非方法）且带函数体的泛型函数。方法 / 泛型结构体
///   （如 `Vec<T>`、`Option<T>`）由运行时容器支持，不在本阶段展开，以免破坏
///   现有行为。
/// - 无函数体的泛型函数（如 `io::println<T>`）由 cranelift 的
///   `builtin_runtime` 按名分发，这里原样保留其名字、清空泛型信息即可。
/// - 若某调用点无法推断出具体类型参数，则保留原调用与被调泛型函数，作为
///   兜底，保证链路仍然可链接。
pub struct Monomorphizer {
    /// (泛型函数名, 类型参数序列) -> 对应实例名。用于去重，避免同一实例
    /// 被反复生成（也保证递归/互相调用能终止）。
    instances: HashMap<(String, Vec<DataType>), String>,
    /// 已生成的全部实例函数。
    generated: Vec<IRFunction>,
    /// 调用点实参类型推断所需的当前函数局部变量类型表。
    var_types: HashMap<String, DataType>,
    /// 已占用的实例名集合，用于命名去歧义（保证不同 key 不与同名字符串冲突）。
    used_names: HashSet<String>,
    /// 当前实例化嵌套深度。用于限制递归/互相递归泛型的展开深度，防止
    /// 类型组合无界的泛型（如 `T -> T[] -> T[][] -> ...`）无限生成实例。
    expand_depth: usize,
    /// 无法被实例化的泛型模板名（推断失败，或实例化到达深度上限）。这些
    /// 名字对应的原模板会被保留到输出作为兜底，避免调用点悬空。
    deferred: HashSet<String>,
    generic_methods: HashMap<String, GenericMethodTemplate>,
    struct_templates: HashMap<String, IRStruct>,
    specialized_structs: Vec<IRStruct>,
    implemented_traits: Vec<(String, String)>,
    errors: Vec<String>,
}

#[derive(Clone)]
struct GenericMethodTemplate {
    function: IRFunction,
    struct_params: Vec<String>,
    method_params: Vec<String>,
}

/// 单态化递归展开的最大嵌套深度。超过该深度的泛型调用不再展开，改为保留
/// 原模板兜底，从而在“类型参数空间无界”时能可靠终止。
const MAX_INSTANCE_DEPTH: usize = 64;

impl Monomorphizer {
    pub fn new() -> Self {
        Monomorphizer {
            instances: HashMap::new(),
            generated: Vec::new(),
            var_types: HashMap::new(),
            used_names: HashSet::new(),
            expand_depth: 0,
            deferred: HashSet::new(),
            generic_methods: HashMap::new(),
            struct_templates: HashMap::new(),
            specialized_structs: Vec::new(),
            implemented_traits: Vec::new(),
            errors: Vec::new(),
        }
    }

    /// 对 IR 进行单态化，展开所有泛型函数。
    pub fn monomorphize(&mut self, ir: &GobolIR) -> Result<GobolIR, Vec<String>> {
        let mut result = ir.clone();
        self.errors.clear();
        self.implemented_traits = ir
            .impls
            .iter()
            .filter_map(|implementation| {
                implementation
                    .trait_name
                    .as_ref()
                    .map(|trait_name| (implementation.struct_name.clone(), trait_name.clone()))
            })
            .collect();

        // 收集需要单态化的泛型模板（按名字索引），以及所有函数的返回类型
        //（供调用点实参推断使用）。泛型模板必须是顶层、带函数体。
        let mut generic_by_name: HashMap<String, IRFunction> = HashMap::new();
        let mut generic_methods: HashMap<String, GenericMethodTemplate> = HashMap::new();
        let mut returns_by_name: HashMap<String, DataType> = HashMap::new();
        for f in &ir.functions {
            returns_by_name.insert(f.name.clone(), f.return_type.clone());
            if !f.generic_params.is_empty() && !f.is_method && f.body.is_some() {
                generic_by_name.insert(f.name.clone(), f.clone());
            }
        }
        for imp in &ir.impls {
            for method in &imp.methods {
                returns_by_name.insert(method.name.clone(), method.return_type.clone());
                let prefixed_name = format!("{}::{}", imp.struct_name, method.name);
                returns_by_name
                    .entry(prefixed_name)
                    .or_insert_with(|| method.return_type.clone());

                let mut method_params: Vec<String> = method
                    .generic_params
                    .iter()
                    .filter(|param| !imp.generic_params.contains(param))
                    .cloned()
                    .collect();
                method_params.dedup();
                let mut all_params = imp.generic_params.clone();
                for param in &method_params {
                    if !all_params.contains(param) {
                        all_params.push(param.clone());
                    }
                }
                if !all_params.is_empty() && method.body.is_some() {
                    let mut function = method.clone();
                    function.generic_params = all_params;
                    let base_name = imp
                        .struct_name
                        .split('<')
                        .next()
                        .unwrap_or(&imp.struct_name);
                    let method_name = method.name.rsplit("::").next().unwrap_or(&method.name);
                    generic_methods.insert(
                        format!("{}::{}#{}", base_name, method_name, method.params.len()),
                        GenericMethodTemplate {
                            function,
                            struct_params: imp.generic_params.clone(),
                            method_params,
                        },
                    );
                }
            }
        }

        // 重置单次编译的状态。
        self.instances.clear();
        self.generated.clear();
        self.var_types.clear();
        self.used_names.clear();
        self.expand_depth = 0;
        self.deferred.clear();
        self.generic_methods = generic_methods;
        self.struct_templates = ir
            .structs
            .iter()
            .filter(|definition| !definition.generic_params.is_empty())
            .map(|definition| {
                (
                    definition
                        .name
                        .split('<')
                        .next()
                        .unwrap_or(&definition.name)
                        .to_string(),
                    definition.clone(),
                )
            })
            .collect();
        self.specialized_structs.clear();

        // 输出：非泛型函数原样保留；无函数体的运行时泛型（println 等）保留
        // 原名、清空泛型信息。泛型模板本身不输出，只输出它派生的实例。
        let mut out: Vec<IRFunction> = Vec::new();
        for f in &ir.functions {
            if generic_by_name.contains_key(&f.name) {
                continue;
            }
            let mut f = f.clone();
            if !f.generic_params.is_empty() {
                f.generic_params.clear();
                f.generic_bounds.clear();
            }
            if let Some(body) = &mut f.body {
                self.var_types.clear();
                for parameter in &f.params {
                    self.var_types
                        .insert(parameter.name.clone(), parameter.ty.clone());
                }
                self.rewrite_block(body, &generic_by_name, &mut returns_by_name);
            }
            out.push(f);
        }

        for implementation in &mut result.impls {
            if implementation.generic_params.is_empty() {
                for method in &mut implementation.methods {
                    if let Some(body) = &mut method.body {
                        self.var_types.clear();
                        for parameter in &method.params {
                            self.var_types
                                .insert(parameter.name.clone(), parameter.ty.clone());
                        }
                        self.rewrite_block(body, &generic_by_name, &mut returns_by_name);
                    }
                }
            }
        }

        // 兜底：对于「至少有一个调用点无法被实例化」的泛型模板（推断失败，
        // 或展开到达递归深度上限），保留原模板，从而让那些未改写的调用点
        // 仍能链接到它，避免符号悬空。
        for f in &ir.functions {
            if self.deferred.contains(&f.name) {
                out.push(f.clone());
            }
        }

        out.extend(std::mem::take(&mut self.generated));
        result
            .structs
            .extend(std::mem::take(&mut self.specialized_structs));
        result.functions = out;
        if self.errors.is_empty() {
            Ok(result)
        } else {
            Err(std::mem::take(&mut self.errors))
        }
    }

    // ==================== 调用点改写 ====================

    fn rewrite_block(
        &mut self,
        block: &mut IRBlock,
        generic_by_name: &HashMap<String, IRFunction>,
        returns_by_name: &mut HashMap<String, DataType>,
    ) {
        let saved_var_types = self.var_types.clone();
        for stmt in &mut block.statements {
            match stmt {
                IRStmt::DebugLocation(_) => {}
                IRStmt::Declaration { name, ty, init } => {
                    if let Some(init) = init {
                        self.rewrite_expr(init, generic_by_name, returns_by_name);
                        let t = self.infer_concrete_type(init, &*returns_by_name);
                        if !matches!(t, DataType::Unknown) {
                            let declared_instance = matches!(
                                (&*ty, &t),
                                (DataType::Struct(declared), DataType::Struct(inferred))
                                    if declared.contains('<') && inferred.contains('<')
                            );
                            let declared_array = matches!(&*ty, DataType::Array(_));
                            let effective_type = if declared_instance || declared_array {
                                ty.clone()
                            } else {
                                t.clone()
                            };
                            self.var_types.insert(name.clone(), effective_type);
                            // 若声明类型仍是悬空的泛型占位符（`Struct("T")`，来自
                            // 泛型模板的返回类型，在调用方没有具体含义）而推断出的是
                            // 具体基础类型，则用后者替换 `ty`，避免 Cranelift
                            // “声明类型与值类型不符”的失配。
                            let inferred_non_numeric = matches!(
                                t,
                                DataType::Str
                                    | DataType::Struct(_)
                                    | DataType::Array(_)
                                    | DataType::Tuple(_)
                                    | DataType::Function { .. }
                            );
                            if !declared_instance
                                && ((matches!(*ty, DataType::Struct(_))
                                    && !matches!(t, DataType::Struct(_) | DataType::None_))
                                    || (*ty == DataType::Int && inferred_non_numeric))
                            {
                                *ty = t;
                            }
                        } else if !matches!(*ty, DataType::Unknown | DataType::None_) {
                            self.var_types.insert(name.clone(), ty.clone());
                        }
                    } else if !matches!(*ty, DataType::Unknown | DataType::None_) {
                        self.var_types.insert(name.clone(), ty.clone());
                    }
                }
                IRStmt::Expression(e) => {
                    self.rewrite_expr(e, generic_by_name, returns_by_name);
                }
                IRStmt::Return(e) => {
                    if let Some(e) = e {
                        self.rewrite_expr(e, generic_by_name, returns_by_name);
                    }
                }
                IRStmt::If {
                    cond,
                    then_block,
                    else_block,
                } => {
                    self.rewrite_expr(cond, generic_by_name, returns_by_name);
                    self.rewrite_block(then_block, generic_by_name, returns_by_name);
                    if let Some(else_block) = else_block {
                        self.rewrite_block(else_block, generic_by_name, returns_by_name);
                    }
                }
                IRStmt::While { cond, body } => {
                    self.rewrite_expr(cond, generic_by_name, returns_by_name);
                    self.rewrite_block(body, generic_by_name, returns_by_name);
                }
                IRStmt::For {
                    vars,
                    iterable,
                    body,
                } => {
                    self.rewrite_expr(iterable, generic_by_name, returns_by_name);
                    let saved_var_types = self.var_types.clone();
                    if let DataType::Array(element_type) =
                        self.infer_concrete_type(iterable, returns_by_name)
                    {
                        if vars.len() >= 2 {
                            self.var_types.insert(vars[0].clone(), DataType::Int);
                            self.var_types.insert(vars[1].clone(), *element_type);
                        } else if let Some(value_name) = vars.first() {
                            self.var_types.insert(value_name.clone(), *element_type);
                        }
                    }
                    self.rewrite_block(body, generic_by_name, returns_by_name);
                    self.var_types = saved_var_types;
                }
                IRStmt::Assignment { target, value } => {
                    self.rewrite_expr(target, generic_by_name, returns_by_name);
                    self.rewrite_expr(value, generic_by_name, returns_by_name);
                }
                IRStmt::Call {
                    func,
                    args,
                    generic_args,
                } => {
                    for a in args.iter_mut() {
                        self.rewrite_expr(a, generic_by_name, returns_by_name);
                    }
                    self.maybe_rewrite_call(
                        func,
                        args,
                        generic_args,
                        generic_by_name,
                        returns_by_name,
                    );
                    self.maybe_rewrite_static_method_call(
                        func,
                        args,
                        generic_args,
                        generic_by_name,
                        returns_by_name,
                    );
                }
                IRStmt::MethodCall {
                    object,
                    method,
                    args,
                    generic_args,
                } => {
                    self.rewrite_expr(object, generic_by_name, returns_by_name);
                    for a in args.iter_mut() {
                        self.rewrite_expr(a, generic_by_name, returns_by_name);
                    }
                    self.maybe_rewrite_method_call(
                        object,
                        method,
                        args,
                        generic_args,
                        generic_by_name,
                        returns_by_name,
                    );
                }
                IRStmt::Break | IRStmt::Continue => {}
            }
        }
        self.var_types = saved_var_types;
    }

    fn rewrite_expr(
        &mut self,
        expr: &mut IRExpr,
        generic_by_name: &HashMap<String, IRFunction>,
        returns_by_name: &mut HashMap<String, DataType>,
    ) {
        match expr {
            IRExpr::Call {
                func,
                args,
                generic_args,
            } => {
                for a in args.iter_mut() {
                    self.rewrite_expr(a, generic_by_name, returns_by_name);
                }
                let args2 = args.clone();
                self.maybe_rewrite_call(
                    func,
                    &args2,
                    generic_args,
                    generic_by_name,
                    returns_by_name,
                );
                self.maybe_rewrite_static_method_call(
                    func,
                    args,
                    generic_args,
                    generic_by_name,
                    returns_by_name,
                );
            }
            IRExpr::MethodCall {
                object,
                method,
                args,
                generic_args,
            } => {
                self.rewrite_expr(object, generic_by_name, returns_by_name);
                for a in args.iter_mut() {
                    self.rewrite_expr(a, generic_by_name, returns_by_name);
                }
                self.maybe_rewrite_method_call(
                    object,
                    method,
                    args,
                    generic_args,
                    generic_by_name,
                    returns_by_name,
                );
            }
            IRExpr::Binary { left, right, .. } => {
                self.rewrite_expr(left, generic_by_name, returns_by_name);
                self.rewrite_expr(right, generic_by_name, returns_by_name);
            }
            IRExpr::Unary { operand, .. } => {
                self.rewrite_expr(operand, generic_by_name, returns_by_name);
            }
            IRExpr::MemberAccess { object, .. } => {
                self.rewrite_expr(object, generic_by_name, returns_by_name);
            }
            IRExpr::ArrayIndex { array, index } => {
                self.rewrite_expr(array, generic_by_name, returns_by_name);
                self.rewrite_expr(index, generic_by_name, returns_by_name);
            }
            IRExpr::ArrayLiteral(items) => {
                for it in items.iter_mut() {
                    self.rewrite_expr(it, generic_by_name, returns_by_name);
                }
            }
            IRExpr::TupleLiteral(items) => {
                for it in items.iter_mut() {
                    self.rewrite_expr(it, generic_by_name, returns_by_name);
                }
            }
            IRExpr::StructLiteral { fields, .. } => {
                for (_, e) in fields.iter_mut() {
                    self.rewrite_expr(e, generic_by_name, returns_by_name);
                }
            }
            IRExpr::Cast { expr, .. } | IRExpr::Bitcast { expr, .. } => {
                self.rewrite_expr(expr, generic_by_name, returns_by_name);
            }
            IRExpr::Assignment { target, value } => {
                self.rewrite_expr(target, generic_by_name, returns_by_name);
                self.rewrite_expr(value, generic_by_name, returns_by_name);
            }
            IRExpr::IndirectCall { callee, args } => {
                self.rewrite_expr(callee, generic_by_name, returns_by_name);
                for a in args.iter_mut() {
                    self.rewrite_expr(a, generic_by_name, returns_by_name);
                }
            }
            _ => {}
        }
    }

    /// 若 `func` 指向一个泛型模板，则推断其具体类型参数，生成/复用实例并把
    /// `func` 改写为实例名。若无法推断则保持不变（调用方后续保留原模板兜底）。
    #[allow(clippy::too_many_arguments)]
    fn maybe_rewrite_call(
        &mut self,
        func: &mut String,
        args: &[IRExpr],
        generic_args: &[DataType],
        generic_by_name: &HashMap<String, IRFunction>,
        returns_by_name: &mut HashMap<String, DataType>,
    ) {
        let key_name = func.clone();
        let Some(template) = generic_by_name.get(&key_name) else {
            return;
        };
        let Some(type_args) = self.infer_type_args(template, args, generic_args, &*returns_by_name)
        else {
            // 类型参数无法推断：保留原调用，并把模板记入 deferred 以便兜底。
            self.deferred.insert(key_name);
            return;
        };
        let Some(instance_name) = self.ensure_instance(
            &key_name,
            template,
            &type_args,
            generic_by_name,
            returns_by_name,
        ) else {
            // 展开到达递归深度上限：同上，保留原调用，兜底保留模板。
            self.deferred.insert(key_name);
            return;
        };
        *func = instance_name;
    }

    fn maybe_rewrite_method_call(
        &mut self,
        object: &IRExpr,
        method: &mut String,
        args: &[IRExpr],
        generic_args: &[DataType],
        generic_by_name: &HashMap<String, IRFunction>,
        returns_by_name: &mut HashMap<String, DataType>,
    ) {
        let receiver_type = self.infer_concrete_type(object, returns_by_name);
        let DataType::Struct(receiver_name) = receiver_type else {
            return;
        };
        let (base_name, struct_args) =
            parse_generic_type_name(&receiver_name).unwrap_or((receiver_name.clone(), Vec::new()));
        let method_name = method.rsplit("::").next().unwrap_or(method);
        let template_key = format!("{}::{}#{}", base_name, method_name, args.len() + 1);
        let Some(generic_method) = self.generic_methods.get(&template_key).cloned() else {
            return;
        };
        if generic_method.struct_params.len() != struct_args.len() {
            return;
        }

        let struct_bindings: HashMap<String, DataType> = generic_method
            .struct_params
            .iter()
            .cloned()
            .zip(struct_args.iter().cloned())
            .collect();
        let mut method_template = generic_method.function.clone();
        for parameter in &mut method_template.params {
            parameter.ty = if parameter.name == "self" {
                DataType::Struct(receiver_name.clone())
            } else {
                self.substitute_type(&parameter.ty, &struct_bindings)
            };
        }
        method_template.return_type =
            self.substitute_type(&method_template.return_type, &struct_bindings);
        method_template.generic_params = generic_method.method_params.clone();

        let mut call_args = Vec::with_capacity(args.len() + 1);
        call_args.push(object.clone());
        call_args.extend_from_slice(args);
        let Some(method_args) =
            self.infer_type_args(&method_template, &call_args, generic_args, returns_by_name)
        else {
            return;
        };
        if let Err(message) = self.validate_generic_bounds(&method_template, &method_args) {
            self.errors.push(message);
            return;
        }
        let mut type_args = struct_args.clone();
        type_args.extend(method_args.iter().cloned());
        let instance_key = (template_key.clone(), type_args.clone());
        if let Some(instance_name) = self.instances.get(&instance_key) {
            *method = instance_name
                .rsplit("::")
                .next()
                .unwrap_or(method)
                .to_string();
            return;
        }
        if self.expand_depth >= MAX_INSTANCE_DEPTH {
            return;
        }

        let specialized_method = if method_args.is_empty() {
            method_name.to_string()
        } else {
            format!(
                "{}__{}",
                method_name,
                method_args
                    .iter()
                    .map(sanitize_type_name)
                    .collect::<Vec<_>>()
                    .join("_")
            )
        };
        let instance_name = format!("{}::{}", receiver_name, specialized_method);
        self.instances.insert(instance_key, instance_name.clone());
        self.used_names.insert(instance_name.clone());

        if !generic_method.struct_params.is_empty()
            && !self
                .specialized_structs
                .iter()
                .any(|definition| definition.name == receiver_name)
            && let Some(template) = self.struct_templates.get(&base_name)
        {
            let mut definition = template.clone();
            definition.name = receiver_name.clone();
            definition.generic_params.clear();
            for field in &mut definition.fields {
                field.ty = self.substitute_type(&field.ty, &struct_bindings);
            }
            self.specialized_structs.push(definition);
        }

        let mut type_bindings = struct_bindings;
        type_bindings.extend(
            generic_method
                .method_params
                .iter()
                .cloned()
                .zip(method_args),
        );
        let specialized_owner = receiver_name.clone();
        let mut instance = generic_method.function;
        instance.name = instance_name.clone();
        instance.struct_name = Some(specialized_owner.clone());
        instance.generic_params.clear();
        instance.generic_bounds.clear();
        for parameter in &mut instance.params {
            parameter.ty = if parameter.name == "self" {
                DataType::Struct(specialized_owner.clone())
            } else {
                self.substitute_type(&parameter.ty, &type_bindings)
            };
        }
        instance.return_type = self.substitute_type(&instance.return_type, &type_bindings);
        if let Some(body) = &mut instance.body {
            self.substitute_in_block(body, &type_bindings);
            let saved_var_types = self.var_types.clone();
            self.expand_depth += 1;
            self.var_types.clear();
            for parameter in &instance.params {
                self.var_types
                    .insert(parameter.name.clone(), parameter.ty.clone());
            }
            self.rewrite_block(body, generic_by_name, returns_by_name);
            self.expand_depth -= 1;
            self.var_types = saved_var_types;
        }
        returns_by_name.insert(instance_name.clone(), instance.return_type.clone());
        self.generated.push(instance);
        *method = specialized_method;
    }

    fn maybe_rewrite_static_method_call(
        &mut self,
        function: &mut String,
        args: &[IRExpr],
        generic_args: &[DataType],
        generic_by_name: &HashMap<String, IRFunction>,
        returns_by_name: &mut HashMap<String, DataType>,
    ) {
        let (owner, method_name) = function
            .rsplit_once("::")
            .unwrap_or(("", function.as_str()));
        if let Some((object, method_args)) = args.split_first()
            && let DataType::Struct(receiver_name) =
                self.infer_concrete_type(object, returns_by_name)
        {
            let receiver_base = receiver_name
                .split('<')
                .next()
                .unwrap_or(&receiver_name)
                .rsplit("::")
                .next()
                .unwrap_or(&receiver_name);
            let owner_base = owner.rsplit("::").next().unwrap_or(owner);
            if owner.is_empty() || receiver_base == owner_base {
                let mut specialized_method = method_name.to_string();
                self.maybe_rewrite_method_call(
                    object,
                    &mut specialized_method,
                    method_args,
                    generic_args,
                    generic_by_name,
                    returns_by_name,
                );
                if specialized_method != method_name {
                    *function = format!("{}::{}", receiver_name, specialized_method);
                }
                return;
            }
        }
        if owner.is_empty() {
            return;
        }
        let specialized_owner = if !owner.contains('<') && !generic_args.is_empty() {
            format!(
                "{}<{}>",
                owner,
                generic_args
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        } else {
            owner.to_string()
        };
        let mut method_name = method_name.to_string();
        let type_object = IRExpr::StructLiteral {
            name: specialized_owner.clone(),
            fields: Vec::new(),
        };
        self.maybe_rewrite_method_call(
            &type_object,
            &mut method_name,
            args,
            generic_args,
            generic_by_name,
            returns_by_name,
        );
        if method_name != function.rsplit("::").next().unwrap_or(function) {
            *function = format!("{}::{}", specialized_owner, method_name);
        }
    }

    fn validate_generic_bounds(
        &self,
        template: &IRFunction,
        type_args: &[DataType],
    ) -> Result<(), String> {
        for (type_param, trait_bounds) in &template.generic_bounds {
            let Some(index) = template
                .generic_params
                .iter()
                .position(|parameter| parameter == type_param)
            else {
                continue;
            };
            let Some(actual_type) = type_args.get(index) else {
                continue;
            };
            if matches!(actual_type, DataType::Unknown) {
                continue;
            }
            let actual_name = match actual_type {
                DataType::Struct(name) => name.split('<').next().unwrap_or(name).to_string(),
                _ => actual_type.to_string(),
            };

            for trait_bound in trait_bounds {
                let expected_trait = trait_bound
                    .split('<')
                    .next()
                    .unwrap_or(trait_bound)
                    .rsplit("::")
                    .next()
                    .unwrap_or(trait_bound);
                let implemented = self.implemented_traits.iter().any(
                    |(implementation_type, implementation_trait)| {
                        let implementation_base = implementation_type
                            .split('<')
                            .next()
                            .unwrap_or(implementation_type);
                        let implementation_trait = implementation_trait
                            .split('<')
                            .next()
                            .unwrap_or(implementation_trait)
                            .rsplit("::")
                            .next()
                            .unwrap_or(implementation_trait);
                        implementation_base == actual_name.as_str()
                            && implementation_trait == expected_trait
                    },
                );
                if !implemented {
                    return Err(format!(
                        "Type '{}' does not implement trait '{}' required by '{}'",
                        actual_type, trait_bound, template.name
                    ));
                }
            }
        }
        Ok(())
    }

    /// 为泛型模板在某一组具体类型下的调用求实例；若已存在则直接返回其实例名。
    /// 生成实例时会对函数整体替换类型，并改写其实例体内对其它泛型的调用。
    /// 返回 None 表示展开到达递归深度上限，调用方应保留原调用并兜底保留模板。
    fn ensure_instance(
        &mut self,
        name: &str,
        template: &IRFunction,
        type_args: &[DataType],
        generic_by_name: &HashMap<String, IRFunction>,
        returns_by_name: &mut HashMap<String, DataType>,
    ) -> Option<String> {
        let key = (name.to_string(), type_args.to_vec());
        if let Some(existing) = self.instances.get(&key) {
            return Some(existing.clone());
        }
        if let Err(message) = self.validate_generic_bounds(template, type_args) {
            self.errors.push(message);
            return None;
        }
        // 递归深度保险丝：防止类型参数空间无界的泛型（如 `T -> T[] -> T[][]`
        // -> ...）无限生成实例。超限时不再继续展开,交由调用方兜底。
        if self.expand_depth >= MAX_INSTANCE_DEPTH {
            return None;
        }
        self.expand_depth += 1;
        let result = self.expand_instance(
            &key,
            name,
            template,
            type_args,
            generic_by_name,
            returns_by_name,
        );
        self.expand_depth -= 1;
        result
    }

    /// 执行实际的实例生成（调用前应已通过深度限制检查）。
    fn expand_instance(
        &mut self,
        key: &(String, Vec<DataType>),
        name: &str,
        template: &IRFunction,
        type_args: &[DataType],
        generic_by_name: &HashMap<String, IRFunction>,
        returns_by_name: &mut HashMap<String, DataType>,
    ) -> Option<String> {
        let instance_name = self.instance_name(name, type_args);
        self.used_names.insert(instance_name.clone());
        self.instances.insert(key.clone(), instance_name.clone());

        let mut instance = template.clone();
        instance.name = instance_name.clone();
        instance.generic_params.clear();
        instance.generic_bounds.clear();

        // 建立类型映射：泛型形参 -> 具体类型。
        let mut type_map = HashMap::new();
        for (i, param) in template.generic_params.iter().enumerate() {
            if i < type_args.len() {
                type_map.insert(param.clone(), type_args[i].clone());
            }
        }

        for param in &mut instance.params {
            param.ty = self.substitute_type(&param.ty, &type_map);
        }
        instance.return_type = self.substitute_type(&instance.return_type, &type_map);
        if let Some(body) = &mut instance.body {
            self.substitute_in_block(body, &type_map);
            // 改写实例体内部的调用点（一个泛型调用另一个泛型）。
            self.var_types.clear();
            self.rewrite_block(body, generic_by_name, returns_by_name);
        }

        // 让链式泛型调用（identity(identity(5))）的外层实参推断能看到该实例的
        // 返回类型。
        returns_by_name.insert(instance_name.clone(), instance.return_type.clone());

        self.generated.push(instance);
        Some(instance_name)
    }

    // ==================== 具体类型推断 ====================

    /// 依据调用点实参推断泛型模板的具体类型参数。优先使用显式 generic_args，
    /// 否则把每个实参与对应形参做类型统一。任一泛型形参无法确定时返回 None。
    fn infer_type_args(
        &self,
        template: &IRFunction,
        args: &[IRExpr],
        generic_args: &[DataType],
        returns_by_name: &HashMap<String, DataType>,
    ) -> Option<Vec<DataType>> {
        if !generic_args.is_empty() {
            if generic_args.len() == template.generic_params.len() {
                return Some(generic_args.to_vec());
            }
            return None;
        }

        let mut type_map: HashMap<String, DataType> = HashMap::new();
        for (i, arg) in args.iter().enumerate() {
            if let Some(param) = template.params.get(i) {
                let actual = self.infer_concrete_type(arg, returns_by_name);
                if self.unify_type(&param.ty, &actual, &mut type_map) {
                    // 同一泛型形参被多个实参约束成互相矛盾的具体类型：无法给出
                    // 一致的实例，按未推断处理（保留模板兜底）。
                    return None;
                }
            }
        }
        let ordered: Vec<DataType> = template
            .generic_params
            .iter()
            .map(|p| type_map.get(p).cloned())
            .collect::<Option<Vec<_>>>()?;
        Some(ordered)
    }

    /// 把 pattern 形参类型与 actual 具体类型统一：将形参中的泛型形参绑定到
    /// actual 的对应具体类型。返回 true 表示检测到矛盾（同一泛型形参已绑定到
    /// 一个不同的具体类型），调用方应视为无法推断。
    fn unify_type(
        &self,
        pattern: &DataType,
        actual: &DataType,
        type_map: &mut HashMap<String, DataType>,
    ) -> bool {
        match pattern {
            DataType::Struct(name) if !matches!(actual, DataType::None_ | DataType::Unknown) => {
                match type_map.get(name) {
                    Some(existing) if existing != actual => true,
                    Some(_) => false,
                    None => {
                        type_map.insert(name.clone(), actual.clone());
                        false
                    }
                }
            }
            DataType::Array(inner) => {
                if let DataType::Array(a) = actual {
                    self.unify_type(inner, a, type_map)
                } else {
                    false
                }
            }
            DataType::Nullable(inner) => {
                if let DataType::Nullable(a) = actual {
                    self.unify_type(inner, a, type_map)
                } else {
                    false
                }
            }
            DataType::Pointer(inner) => match actual {
                DataType::Pointer(actual_inner) | DataType::Reference(actual_inner) => {
                    self.unify_type(inner, actual_inner, type_map)
                }
                _ => false,
            },
            DataType::Reference(inner) => match actual {
                DataType::Reference(actual_inner) => self.unify_type(inner, actual_inner, type_map),
                _ => false,
            },
            _ => false,
        }
    }

    /// 轻量实参类型推断：确定表达式对应的具体类型（用于泛型实例选择）。
    fn infer_concrete_type(
        &self,
        expr: &IRExpr,
        returns_by_name: &HashMap<String, DataType>,
    ) -> DataType {
        match expr {
            IRExpr::Literal(LitValue::Int(_)) => DataType::Int,
            IRExpr::Literal(LitValue::Float(_)) => DataType::Float,
            IRExpr::Literal(LitValue::Bool(_)) => DataType::Bool,
            IRExpr::Literal(LitValue::Str(_)) => DataType::Str,
            IRExpr::Literal(LitValue::None) => DataType::None_,
            IRExpr::Variable(name) => match self
                .var_types
                .get(name)
                .cloned()
                .unwrap_or(DataType::Unknown)
            {
                DataType::Reference(inner) => *inner,
                other => other,
            },
            IRExpr::StructLiteral { name, .. } => DataType::Struct(name.clone()),
            IRExpr::Binary { op, left, right } => {
                // 比较 / 逻辑运算符结果恒为 Bool。
                if matches!(
                    op.as_str(),
                    "==" | "!=" | "<" | ">" | "<=" | ">=" | "&&" | "||"
                ) {
                    return DataType::Bool;
                }
                let lt = self.infer_concrete_type(left, returns_by_name);
                let rt = self.infer_concrete_type(right, returns_by_name);
                // 数字提升：任一操作数为 Float 则结果为 Float。
                if matches!(lt, DataType::Float) || matches!(rt, DataType::Float) {
                    return DataType::Float;
                }
                // 字符串拼接（+）：任一侧为 Str 即结果为 Str。
                if op == "+" && (matches!(lt, DataType::Str) || matches!(rt, DataType::Str)) {
                    return DataType::Str;
                }
                // 一侧类型无法确定时，尽量采用已知的一侧；两侧都确定且一致时
                // 保留该类型（Int、Float 已在前面的提升中处理，这里覆盖 Str、
                // Struct、Bool 等相等类型）。
                if matches!(lt, DataType::Unknown) && !matches!(rt, DataType::Unknown) {
                    return rt;
                }
                if matches!(rt, DataType::Unknown) && !matches!(lt, DataType::Unknown) {
                    return lt;
                }
                rt
            }
            IRExpr::Unary { op, operand } => match op.as_str() {
                "&" => DataType::Reference(Box::new(
                    self.infer_concrete_type(operand, returns_by_name),
                )),
                "*" => match self.infer_concrete_type(operand, returns_by_name) {
                    DataType::Pointer(inner) => *inner,
                    _ => DataType::Unknown,
                },
                _ => self.infer_concrete_type(operand, returns_by_name),
            },
            IRExpr::Call { func, .. } => returns_by_name
                .get(func)
                .cloned()
                .unwrap_or(DataType::Unknown),
            IRExpr::MethodCall { object, method, .. } => {
                if method == "new"
                    && let IRExpr::Variable(name) = object.as_ref()
                {
                    return DataType::Struct(name.clone());
                }
                if let DataType::Struct(struct_name) =
                    self.infer_concrete_type(object, returns_by_name)
                {
                    let full = format!("{}::{}", struct_name, method);
                    if let Some(dt) = returns_by_name.get(&full) {
                        return dt.clone();
                    }
                }
                if let IRExpr::Variable(name) = object.as_ref() {
                    let full = format!("{}::{}", name, method);
                    if let Some(dt) = returns_by_name.get(&full) {
                        return dt.clone();
                    }
                }
                DataType::Unknown
            }
            IRExpr::MemberAccess { object, member } => {
                if let DataType::Tuple(elements) = self.infer_concrete_type(object, returns_by_name)
                    && let Ok(index) = member.parse::<usize>()
                {
                    return elements.get(index).cloned().unwrap_or(DataType::Unknown);
                }
                DataType::Unknown
            }
            IRExpr::Cast { target, .. } => target.clone(),
            IRExpr::Bitcast { target, .. } => target.clone(),
            IRExpr::ArrayLiteral(items) => {
                let elem = items
                    .first()
                    .map(|e| self.infer_concrete_type(e, returns_by_name))
                    .unwrap_or(DataType::Unknown);
                DataType::Array(Box::new(elem))
            }
            IRExpr::TupleLiteral(items) => DataType::Tuple(
                items
                    .iter()
                    .map(|item| self.infer_concrete_type(item, returns_by_name))
                    .collect(),
            ),
            IRExpr::Assignment { value, .. } => self.infer_concrete_type(value, returns_by_name),
            _ => DataType::Unknown,
        }
    }

    // ==================== 实例生成与命名 ====================

    /// 生成稳定、可读的实例名。完全由“模板名 + 具体类型参数”决定，与处理
    /// 顺序、Hash / 计数无关，因此同一程序的多次编译会得到一致的实例名
    /// （便于 diff、缓存与调试）。当不同 key 经 `sanitize_type_name` 折叠出
    /// 相同字符串（极端边界）时，用递减后缀去歧义并保证唯一。
    fn instance_name(&self, name: &str, type_args: &[DataType]) -> String {
        let mut base = name.to_string();
        for t in type_args {
            base.push_str("__");
            base.push_str(&sanitize_type_name(t));
        }
        if base == *name {
            // 无类型参数（理论上泛型模板不会发生），退化为原名即唯一。
            return base;
        }
        if !self.used_names.contains(&base) {
            return base;
        }
        let mut candidate = format!("{}__dup", base);
        let mut i = 1;
        while self.used_names.contains(&candidate) {
            candidate = format!("{}__dup{}", base, i);
            i += 1;
        }
        candidate
    }

    fn substitute_type(&self, dt: &DataType, type_map: &HashMap<String, DataType>) -> DataType {
        match dt {
            DataType::Struct(name) => {
                if let Some(actual) = type_map.get(name) {
                    actual.clone()
                } else if let Some((base_name, arguments)) = parse_generic_type_name(name) {
                    let arguments = arguments
                        .iter()
                        .map(|argument| self.substitute_type(argument, type_map))
                        .map(|argument| argument.to_string())
                        .collect::<Vec<_>>()
                        .join(", ");
                    DataType::Struct(format!("{}<{}>", base_name, arguments))
                } else {
                    dt.clone()
                }
            }
            DataType::Nullable(inner) => {
                DataType::Nullable(Box::new(self.substitute_type(inner, type_map)))
            }
            DataType::Array(inner) => {
                DataType::Array(Box::new(self.substitute_type(inner, type_map)))
            }
            DataType::Tuple(elements) => DataType::Tuple(
                elements
                    .iter()
                    .map(|element| self.substitute_type(element, type_map))
                    .collect(),
            ),
            DataType::Reference(inner) => {
                DataType::Reference(Box::new(self.substitute_type(inner, type_map)))
            }
            DataType::Pointer(inner) => {
                DataType::Pointer(Box::new(self.substitute_type(inner, type_map)))
            }
            DataType::Function {
                parameters,
                return_type,
            } => DataType::Function {
                parameters: parameters
                    .iter()
                    .map(|parameter| self.substitute_type(parameter, type_map))
                    .collect(),
                return_type: Box::new(self.substitute_type(return_type, type_map)),
            },
            _ => dt.clone(),
        }
    }

    /// 递归替换语句序列中出现的所有 DataType（声明、cast 目标、嵌套调用点、
    /// 以及表达式树里各处的类型标注）。
    fn substitute_in_block(&self, block: &mut IRBlock, type_map: &HashMap<String, DataType>) {
        for stmt in &mut block.statements {
            match stmt {
                IRStmt::DebugLocation(_) => {}
                IRStmt::Declaration { ty, init, .. } => {
                    *ty = self.substitute_type(ty, type_map);
                    if let Some(init) = init {
                        self.substitute_in_expr(init, type_map);
                    }
                }
                IRStmt::Expression(e) => self.substitute_in_expr(e, type_map),
                IRStmt::Return(Some(e)) => self.substitute_in_expr(e, type_map),
                IRStmt::Return(None) => {}
                IRStmt::If {
                    cond,
                    then_block,
                    else_block,
                } => {
                    self.substitute_in_expr(cond, type_map);
                    self.substitute_in_block(then_block, type_map);
                    if let Some(else_block) = else_block {
                        self.substitute_in_block(else_block, type_map);
                    }
                }
                IRStmt::While { cond, body } => {
                    self.substitute_in_expr(cond, type_map);
                    self.substitute_in_block(body, type_map);
                }
                IRStmt::For { iterable, body, .. } => {
                    self.substitute_in_expr(iterable, type_map);
                    self.substitute_in_block(body, type_map);
                }
                IRStmt::Assignment { target, value } => {
                    self.substitute_in_expr(target, type_map);
                    self.substitute_in_expr(value, type_map);
                }
                IRStmt::Call {
                    args, generic_args, ..
                } => {
                    for a in args.iter_mut() {
                        self.substitute_in_expr(a, type_map);
                    }
                    for ga in generic_args.iter_mut() {
                        *ga = self.substitute_type(ga, type_map);
                    }
                }
                IRStmt::MethodCall {
                    object,
                    args,
                    generic_args,
                    ..
                } => {
                    self.substitute_in_expr(object, type_map);
                    for a in args.iter_mut() {
                        self.substitute_in_expr(a, type_map);
                    }
                    for ga in generic_args.iter_mut() {
                        *ga = self.substitute_type(ga, type_map);
                    }
                }
                IRStmt::Break | IRStmt::Continue => {}
            }
        }
    }

    fn substitute_in_expr(&self, expr: &mut IRExpr, type_map: &HashMap<String, DataType>) {
        match expr {
            IRExpr::Call {
                args, generic_args, ..
            } => {
                for a in args.iter_mut() {
                    self.substitute_in_expr(a, type_map);
                }
                for ga in generic_args.iter_mut() {
                    *ga = self.substitute_type(ga, type_map);
                }
            }
            IRExpr::MethodCall {
                object,
                args,
                generic_args,
                ..
            } => {
                self.substitute_in_expr(object, type_map);
                for a in args.iter_mut() {
                    self.substitute_in_expr(a, type_map);
                }
                for ga in generic_args.iter_mut() {
                    *ga = self.substitute_type(ga, type_map);
                }
            }
            IRExpr::Binary { left, right, .. } => {
                self.substitute_in_expr(left, type_map);
                self.substitute_in_expr(right, type_map);
            }
            IRExpr::Unary { operand, .. } => self.substitute_in_expr(operand, type_map),
            IRExpr::MemberAccess { object, .. } => self.substitute_in_expr(object, type_map),
            IRExpr::ArrayIndex { array, index } => {
                self.substitute_in_expr(array, type_map);
                self.substitute_in_expr(index, type_map);
            }
            IRExpr::ArrayLiteral(items) => {
                for it in items.iter_mut() {
                    self.substitute_in_expr(it, type_map);
                }
            }
            IRExpr::TupleLiteral(items) => {
                for it in items.iter_mut() {
                    self.substitute_in_expr(it, type_map);
                }
            }
            IRExpr::StructLiteral { name, fields } => {
                if let Some((base_name, arguments)) = parse_generic_type_name(name) {
                    let arguments = arguments
                        .iter()
                        .map(|argument| self.substitute_type(argument, type_map))
                        .map(|argument| argument.to_string())
                        .collect::<Vec<_>>()
                        .join(", ");
                    *name = format!("{}<{}>", base_name, arguments);
                }
                for (_, e) in fields.iter_mut() {
                    self.substitute_in_expr(e, type_map);
                }
            }
            IRExpr::Cast { expr, target } => {
                self.substitute_in_expr(expr, type_map);
                *target = self.substitute_type(target, type_map);
            }
            IRExpr::Bitcast { expr, target } => {
                self.substitute_in_expr(expr, type_map);
                *target = self.substitute_type(target, type_map);
            }
            IRExpr::Assignment { target, value } => {
                self.substitute_in_expr(target, type_map);
                self.substitute_in_expr(value, type_map);
            }
            IRExpr::IndirectCall { callee, args } => {
                self.substitute_in_expr(callee, type_map);
                for a in args.iter_mut() {
                    self.substitute_in_expr(a, type_map);
                }
            }
            _ => {}
        }
    }
}

impl Default for Monomorphizer {
    fn default() -> Self {
        Self::new()
    }
}

fn parse_generic_type_name(name: &str) -> Option<(String, Vec<DataType>)> {
    let open = name.find('<')?;
    if !name.ends_with('>') {
        return None;
    }
    let base_name = name[..open].trim().to_string();
    let arguments = &name[open + 1..name.len() - 1];
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (index, ch) in arguments.char_indices() {
        match ch {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(arguments[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    if !arguments.trim().is_empty() {
        parts.push(arguments[start..].trim());
    }
    Some((
        base_name,
        parts.into_iter().map(parse_data_type_name).collect(),
    ))
}

fn parse_data_type_name(name: &str) -> DataType {
    let name = name.trim();
    if let Some(inner) = name.strip_suffix("[]") {
        return DataType::Array(Box::new(parse_data_type_name(inner)));
    }
    if let Some(inner) = name.strip_suffix('?') {
        return DataType::Nullable(Box::new(parse_data_type_name(inner)));
    }
    if let Some(inner) = name.strip_prefix('&') {
        return DataType::Reference(Box::new(parse_data_type_name(inner)));
    }
    if let Some(inner) = name.strip_prefix('*') {
        return DataType::Pointer(Box::new(parse_data_type_name(inner)));
    }
    match name {
        "int" => DataType::Int,
        "float" => DataType::Float,
        "str" => DataType::Str,
        "bool" => DataType::Bool,
        "byte" => DataType::Byte,
        "none" | "()" => DataType::None_,
        _ => DataType::Struct(name.to_string()),
    }
}

fn substitute_ir_data_type(data_type: &DataType, bindings: &HashMap<String, DataType>) -> DataType {
    match data_type {
        DataType::Struct(name) => {
            if let Some(replacement) = bindings.get(name) {
                return replacement.clone();
            }
            if let Some((base, arguments)) = parse_generic_type_name(name) {
                let arguments = arguments
                    .iter()
                    .map(|argument| substitute_ir_data_type(argument, bindings))
                    .map(|argument| argument.to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                return DataType::Struct(format!("{}<{}>", base, arguments));
            }
            data_type.clone()
        }
        DataType::Nullable(inner) => {
            DataType::Nullable(Box::new(substitute_ir_data_type(inner, bindings)))
        }
        DataType::Array(inner) => {
            DataType::Array(Box::new(substitute_ir_data_type(inner, bindings)))
        }
        DataType::Reference(inner) => {
            DataType::Reference(Box::new(substitute_ir_data_type(inner, bindings)))
        }
        DataType::Pointer(inner) => {
            DataType::Pointer(Box::new(substitute_ir_data_type(inner, bindings)))
        }
        DataType::Tuple(elements) => DataType::Tuple(
            elements
                .iter()
                .map(|element| substitute_ir_data_type(element, bindings))
                .collect(),
        ),
        DataType::Function {
            parameters,
            return_type,
        } => DataType::Function {
            parameters: parameters
                .iter()
                .map(|parameter| substitute_ir_data_type(parameter, bindings))
                .collect(),
            return_type: Box::new(substitute_ir_data_type(return_type, bindings)),
        },
        _ => data_type.clone(),
    }
}

/// 把 DataType 折叠成一个用于实例命名的、仅含字母数字与下划线的短标识。
fn sanitize_type_name(dt: &DataType) -> String {
    let s = dt.to_string();
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        "None".to_string()
    } else {
        out
    }
}

#[cfg(test)]
mod decorator_tests {
    use super::*;

    fn make_func(name: &str, params: &[DataType], ret: DataType) -> IRFunction {
        IRFunction {
            name: name.to_string(),
            generic_params: Vec::new(),
            generic_bounds: Vec::new(),
            params: params
                .iter()
                .enumerate()
                .map(|(i, ty)| IRParam {
                    name: format!("p{i}"),
                    ty: ty.clone(),
                })
                .collect(),
            return_type: ret,
            body: Some(IRBlock {
                statements: Vec::new(),
            }),
            is_main: false,
            is_method: false,
            struct_name: None,
            attributes: Vec::new(),
            is_variadic: false,
        }
    }

    fn int_fn() -> DataType {
        DataType::Function {
            parameters: vec![DataType::Int],
            return_type: Box::new(DataType::Int),
        }
    }

    fn void_fn() -> DataType {
        DataType::Function {
            parameters: Vec::new(),
            return_type: Box::new(DataType::Int),
        }
    }

    /// A `#[attr]`-marked handler function.
    fn handler_func(name: &str, params: &[DataType], ret: DataType) -> IRFunction {
        let mut func = make_func(name, params, ret);
        func.attributes = vec![Attribute::new("attr")];
        func
    }

    fn find<'a>(ir: &'a GobolIR, name: &str) -> &'a IRFunction {
        ir.functions
            .iter()
            .find(|f| f.name == name)
            .unwrap_or_else(|| panic!("function `{}` not found", name))
    }

    // IRExpr has no PartialEq; these helpers assert one argument shape.
    fn assert_str_arg(expr: &IRExpr, expected: &str) {
        match expr {
            IRExpr::Literal(LitValue::Str(s)) => assert_eq!(s, expected),
            other => panic!("expected string literal `{expected}`, got {:?}", other),
        }
    }

    fn assert_int_arg(expr: &IRExpr, expected: i64) {
        match expr {
            IRExpr::Literal(LitValue::Int(n)) => assert_eq!(*n, expected),
            other => panic!("expected int literal `{expected}`, got {:?}", other),
        }
    }

    fn assert_func_ref(expr: &IRExpr, expected: &str) {
        match expr {
            IRExpr::FuncRef(name) => assert_eq!(name, expected),
            other => panic!("expected func ref `{expected}`, got {:?}", other),
        }
    }

    fn assert_var(expr: &IRExpr, expected: &str) {
        match expr {
            IRExpr::Variable(name) => assert_eq!(name, expected),
            other => panic!("expected variable `{expected}`, got {:?}", other),
        }
    }

    #[test]
    fn decorator_renames_original_and_synthesizes_wrapper() {
        let mut ir = GobolIR {
            functions: vec![
                handler_func(
                    "traced",
                    &[DataType::Str, int_fn(), DataType::Int],
                    DataType::Int,
                ),
                make_func("compute", &[DataType::Int], DataType::Int),
            ],
            structs: Vec::new(),
            impls: Vec::new(),
            main_function: None,
            globals: Vec::new(),
        };
        ir.functions[1].attributes = vec![Attribute::new("traced").with_value("double")];

        apply_attribute_decorators(&mut ir).expect("decoration should succeed");

        // [traced(handler), __attr_orig_compute(orig), compute(wrapper)]
        assert_eq!(ir.functions.len(), 3);
        assert!(find(&ir, "__attr_orig_compute").body.is_some());
        let wrapper = find(&ir, "compute");
        assert_eq!(wrapper.params.len(), 1);
        // Body: return traced("double", &__attr_orig_compute, p0)
        let stmts = &wrapper.body.as_ref().expect("wrapper body").statements;
        assert_eq!(stmts.len(), 1);
        match &stmts[0] {
            IRStmt::Return(Some(IRExpr::Call { func, args, .. })) => {
                assert_eq!(func, "traced");
                assert_eq!(args.len(), 3);
                assert_str_arg(&args[0], "double");
                assert_func_ref(&args[1], "__attr_orig_compute");
                assert_var(&args[2], "p0");
            }
            other => panic!("expected a wrapped call, got {:?}", other),
        }
    }

    #[test]
    fn decorators_compose_in_source_order() {
        // #[a] #[b] func f  ==  f = a(b(f)): `a` is the outermost wrapper.
        let mut ir = GobolIR {
            functions: vec![
                handler_func("a", &[int_fn(), DataType::Int], DataType::Int),
                handler_func("b", &[int_fn(), DataType::Int], DataType::Int),
                make_func("f", &[DataType::Int], DataType::Int),
            ],
            structs: Vec::new(),
            impls: Vec::new(),
            main_function: None,
            globals: Vec::new(),
        };
        ir.functions[2].attributes = vec![Attribute::new("a"), Attribute::new("b")];

        apply_attribute_decorators(&mut ir).expect("decoration should succeed");

        let outer = find(&ir, "f");
        let inner = find(&ir, "__attr_wrap_b_f");
        // Argument-less decorators: args = [&target, ...forwarded call args].
        let (outer_callee, outer_target) = match &outer.body.as_ref().expect("body").statements[0] {
            IRStmt::Return(Some(IRExpr::Call { func, args, .. })) => {
                (func.clone(), args[0].clone())
            }
            other => panic!("expected a call, got {:?}", other),
        };
        assert_eq!(outer_callee, "a");
        assert_func_ref(&outer_target, "__attr_wrap_b_f");
        let (inner_callee, inner_target) = match &inner.body.as_ref().expect("body").statements[0] {
            IRStmt::Return(Some(IRExpr::Call { func, args, .. })) => {
                (func.clone(), args[0].clone())
            }
            other => panic!("expected a call, got {:?}", other),
        };
        assert_eq!(inner_callee, "b");
        assert_func_ref(&inner_target, "__attr_orig_f");
        match &inner.body.as_ref().expect("body").statements[0] {
            IRStmt::Return(Some(IRExpr::Call { args, .. })) => assert_var(&args[1], "p0"),
            other => panic!("expected a call, got {:?}", other),
        }
    }

    #[test]
    fn decorator_signature_mismatch_is_an_error() {
        // The handler wraps func(): int, but the target is func(int): int.
        let mut ir = GobolIR {
            functions: vec![
                handler_func("traced", &[DataType::Str, void_fn()], DataType::Int),
                make_func("compute", &[DataType::Int], DataType::Int),
            ],
            structs: Vec::new(),
            impls: Vec::new(),
            main_function: None,
            globals: Vec::new(),
        };
        ir.functions[1].attributes = vec![Attribute::new("traced").with_value("x")];

        let err = apply_attribute_decorators(&mut ir).expect_err("signature mismatch must fail");
        assert!(
            err.contains("has no parameter of type"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn int_attribute_arguments_are_typed_by_the_handler() {
        // traced(tag: str, times: int, f: func(): int): int
        let traced = IRFunction {
            name: "traced".to_string(),
            generic_params: Vec::new(),
            generic_bounds: Vec::new(),
            params: vec![
                IRParam {
                    name: "tag".to_string(),
                    ty: DataType::Str,
                },
                IRParam {
                    name: "times".to_string(),
                    ty: DataType::Int,
                },
                IRParam {
                    name: "f".to_string(),
                    ty: void_fn(),
                },
            ],
            return_type: DataType::Int,
            body: Some(IRBlock {
                statements: Vec::new(),
            }),
            is_main: false,
            is_method: false,
            struct_name: None,
            attributes: vec![Attribute::new("attr")],
            is_variadic: false,
        };
        let mut ir = GobolIR {
            functions: vec![traced, make_func("work", &[], DataType::Int)],
            structs: Vec::new(),
            impls: Vec::new(),
            main_function: None,
            globals: Vec::new(),
        };
        ir.functions[1].attributes = vec![
            Attribute::new("traced")
                .with_value("work")
                .with_named("times", "3"),
        ];

        apply_attribute_decorators(&mut ir).expect("decoration should succeed");

        let wrapper = find(&ir, "work");
        let call = match &wrapper.body.as_ref().expect("body").statements[0] {
            IRStmt::Return(Some(IRExpr::Call { args, .. })) => args.clone(),
            other => panic!("expected a call, got {:?}", other),
        };
        assert_eq!(call.len(), 3);
        assert_str_arg(&call[0], "work");
        assert_int_arg(&call[1], 3);
        assert_func_ref(&call[2], "__attr_orig_work");
    }

    #[test]
    fn main_cannot_be_decorated() {
        let mut main_fn = make_func("main", &[], DataType::Int);
        main_fn.is_main = true;
        let mut ir = GobolIR {
            functions: vec![handler_func("a", &[void_fn()], DataType::Int), main_fn],
            structs: Vec::new(),
            impls: Vec::new(),
            main_function: None,
            globals: Vec::new(),
        };
        ir.functions[1].attributes = vec![Attribute::new("a")];

        let err = apply_attribute_decorators(&mut ir).expect_err("main must reject decoration");
        assert!(err.contains("entry point"), "unexpected error: {err}");
    }

    #[test]
    fn format_string_keeps_interpolation_after_escapes_and_unicode() {
        let format = FormatString::new(r"响应:\n {response}");
        assert_eq!(format.get_value(), "响应:\n {response}");
        assert_eq!(
            format.get_variables()[0].pos_in_value as usize,
            format.get_value().find('{').expect("interpolation brace")
        );

        let mut builder = IRBuilder::new();
        format.accept(&mut builder);
        let expression = builder.expr_stack.pop().expect("formatted IR expression");

        fn contains_response(expr: &IRExpr) -> bool {
            match expr {
                IRExpr::Variable(name) => name == "response",
                IRExpr::Binary { left, right, .. } => {
                    contains_response(left) || contains_response(right)
                }
                _ => false,
            }
        }
        fn contains_prefix(expr: &IRExpr) -> bool {
            match expr {
                IRExpr::Literal(LitValue::Str(value)) => value == "响应:\n ",
                IRExpr::Binary { left, right, .. } => {
                    contains_prefix(left) || contains_prefix(right)
                }
                _ => false,
            }
        }

        assert!(contains_response(&expression));
        assert!(contains_prefix(&expression));
    }

    #[test]
    fn try_operator_calls_the_protocol_without_inspecting_enum_layout() {
        let protocol_method = |name: &str, return_type: DataType| IRFunction {
            name: format!("Result<T, E>::{}", name),
            generic_params: vec!["T".to_string(), "E".to_string()],
            generic_bounds: Vec::new(),
            params: vec![IRParam {
                name: "self".to_string(),
                ty: DataType::Struct("Result<T, E>".to_string()),
            }],
            return_type,
            body: Some(IRBlock {
                statements: Vec::new(),
            }),
            is_main: false,
            is_method: true,
            struct_name: Some("Result<T, E>".to_string()),
            attributes: Vec::new(),
            is_variadic: false,
        };
        let mut builder = IRBuilder::new();
        builder.var_types.insert(
            "result".to_string(),
            DataType::Struct("Result<float, str>".to_string()),
        );
        builder.ir.impls.push(IRImpl {
            struct_name: "Result<T, E>".to_string(),
            trait_name: Some("Try<T, E>".to_string()),
            generic_params: vec!["T".to_string(), "E".to_string()],
            methods: vec![
                protocol_method("is_residual", DataType::Bool),
                protocol_method("into_output", DataType::Struct("T".to_string())),
            ],
            attributes: Vec::new(),
        });

        TryOperator::new(Some(Box::new(Identifier::new("result")))).accept(&mut builder);

        assert!(matches!(
            &builder.current_block[0],
            IRStmt::Declaration {
                ty: DataType::Struct(name),
                ..
            } if name == "Result<float, str>"
        ));
        match &builder.current_block[1] {
            IRStmt::If {
                cond: IRExpr::MethodCall { method, .. },
                then_block,
                ..
            } => {
                assert_eq!(method, "is_residual");
                assert!(matches!(
                    then_block.statements.as_slice(),
                    [IRStmt::Return(Some(IRExpr::Variable(_)))]
                ));
            }
            other => panic!("expected protocol branch, got {:?}", other),
        }
        let output = builder.expr_stack.last().expect("try output expression");
        assert!(matches!(
            output,
            IRExpr::MethodCall { method, .. } if method == "into_output"
        ));
        assert_eq!(builder.infer_expr_type(output), DataType::Float);
        assert!(!format!("{:?}", builder.current_block).contains("_tag"));
    }

    fn bounded_function() -> IRFunction {
        IRFunction {
            name: "require_measure".to_string(),
            generic_params: vec!["T".to_string()],
            generic_bounds: vec![("T".to_string(), vec!["Measure".to_string()])],
            params: vec![IRParam {
                name: "value".to_string(),
                ty: DataType::Struct("T".to_string()),
            }],
            return_type: DataType::Struct("T".to_string()),
            body: Some(IRBlock {
                statements: vec![IRStmt::Return(Some(IRExpr::Variable("value".to_string())))],
            }),
            is_main: false,
            is_method: false,
            struct_name: None,
            attributes: Vec::new(),
            is_variadic: false,
        }
    }

    fn bound_call_program(with_impl: bool) -> GobolIR {
        let mut functions = vec![bounded_function(), make_func("main", &[], DataType::Int)];
        functions[1].is_main = true;
        if let Some(body) = &mut functions[1].body {
            body.statements = vec![IRStmt::Return(Some(IRExpr::Call {
                func: "require_measure".to_string(),
                args: vec![IRExpr::StructLiteral {
                    name: "Item".to_string(),
                    fields: Vec::new(),
                }],
                generic_args: Vec::new(),
            }))];
        }
        GobolIR {
            functions,
            structs: Vec::new(),
            impls: if with_impl {
                vec![IRImpl {
                    struct_name: "Item".to_string(),
                    trait_name: Some("Measure".to_string()),
                    generic_params: Vec::new(),
                    methods: Vec::new(),
                    attributes: Vec::new(),
                }]
            } else {
                Vec::new()
            },
            main_function: Some("main".to_string()),
            globals: Vec::new(),
        }
    }

    #[test]
    fn monomorphizer_checks_bounds_and_emits_concrete_instances() {
        let mut monomorphizer = Monomorphizer::new();
        let concrete = monomorphizer
            .monomorphize(&bound_call_program(true))
            .expect("implemented trait bound should pass");
        assert!(concrete.functions.iter().any(|function| {
            function.name == "require_measure__Item"
                && function.generic_params.is_empty()
                && function.return_type == DataType::Struct("Item".to_string())
        }));

        let mut monomorphizer = Monomorphizer::new();
        let errors = monomorphizer
            .monomorphize(&bound_call_program(false))
            .expect_err("missing trait implementation must fail");
        assert!(
            errors
                .iter()
                .any(|error| { error.contains("Type 'Item' does not implement trait 'Measure'") })
        );
    }
}
