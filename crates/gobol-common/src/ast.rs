#![allow(dead_code)]


use std::any::Any;



// ==================== Attribute ====================

/// Represents a `#[name]`, `#[name("value")]`, or `#[name(key = "value")]` attribute.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Attribute {
    pub name: String,
    pub value: Option<String>,
    pub values: Vec<String>,
    pub named: Vec<(String, String)>,
}



impl Attribute {
    pub fn new(name: impl Into<String>) -> Self {
        Attribute {
            name: name.into(),
            value: None,
            values: Vec::new(),
            named: Vec::new(),
        }
    }

    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        let value = value.into();
        self.value = Some(value.clone());
        self.values.push(value);
        self
    }

    pub fn with_named(mut self, key: impl Into<String>, val: impl Into<String>) -> Self {
        self.named.push((key.into(), val.into()));
        self
    }

    pub fn has_attr(attrs: &[Attribute], name: &str) -> bool {
        attrs.iter().any(|a| a.name == name)
    }

    pub fn get_attr_value<'a>(attrs: &'a [Attribute], name: &str) -> Option<&'a str> {
        attrs
            .iter()
            .find(|a| a.name == name)
            .and_then(|a| a.value.as_deref())
    }

    pub fn get_attr_named<'a>(attrs: &'a [Attribute], name: &str, key: &str) -> Option<&'a str> {
        attrs.iter().find(|a| a.name == name).and_then(|a| {
            a.named
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.as_str())
        })
    }
}



// ==================== Attributable Trait ====================

pub trait Attributable {
    fn get_attributes(&self) -> &Vec<Attribute>;
    fn set_attributes(&mut self, attrs: Vec<Attribute>);

    fn has_attr(&self, name: &str) -> bool {
        self.get_attributes().iter().any(|a| a.name == name)
    }

    fn get_attr_value(&self, name: &str) -> Option<&str> {
        self.get_attributes()
            .iter()
            .find(|a| a.name == name)
            .and_then(|a| a.value.as_deref())
    }
}

macro_rules! impl_attributable {
    ($struct_name:ident) => {
        impl Attributable for $struct_name {
            fn get_attributes(&self) -> &Vec<Attribute> {
                &self.attributes
            }
            fn set_attributes(&mut self, attrs: Vec<Attribute>) {
                self.attributes = attrs;
            }
        }
    };
}



// ==================== Visitor ====================

pub trait AstVisitor {
    #[allow(dead_code)]
    fn visit_ast_node(&mut self, _node: &dyn AstNode) {}
    fn visit_program(&mut self, _node: &Program) {}
    #[allow(dead_code)]
    fn visit_statement(&mut self, _node: &dyn Statement) {}
    #[allow(dead_code)]
    fn visit_expression(&mut self, _node: &dyn Expression) {}
    fn visit_block(&mut self, _node: &Block) {}
    fn visit_function(&mut self, _node: &Function) {}
    fn visit_parameter(&mut self, _node: &Parameter) {}
    fn visit_basic_type(&mut self, _node: &BasicType) {}
    #[allow(dead_code)]
    fn visit_type(&mut self, _node: &dyn Type) {}
    fn visit_array_type(&mut self, _node: &ArrayType) {}
    fn visit_reference_type(&mut self, _node: &ReferenceType) {}
    fn visit_pointer_type(&mut self, _node: &PointerType) {}
    #[allow(dead_code)]
    fn visit_function_type(&mut self, _node: &FunctionType) {}
    fn visit_if_statement(&mut self, _node: &IfStatement) {}
    fn visit_while_statement(&mut self, _node: &WhileStatement) {}
    fn visit_for_statement(&mut self, _node: &ForStatement) {}
    fn visit_return_statement(&mut self, _node: &ReturnStatement) {}
    fn visit_break_statement(&mut self, _node: &BreakStatement) {}
    fn visit_continue_statement(&mut self, _node: &ContinueStatement) {}
    fn visit_declaration(&mut self, _node: &Declaration) {}
    fn visit_expression_statement(&mut self, _node: &ExpressionStatement) {}
    fn visit_import_statement(&mut self, _node: &ImportStatement) {}
    fn visit_from_import_statement(&mut self, _node: &FromImportStatement) {}
    fn visit_export_statement(&mut self, _node: &ExportStatement) {}
    fn visit_struct_definition(&mut self, _node: &StructDefinition) {}
    fn visit_impl_block(&mut self, _node: &ImplBlock) {}
    fn visit_trait_definition(&mut self, _node: &TraitDefinition) {}
    fn visit_enum_definition(&mut self, _node: &EnumDefinition) {}
    fn visit_extern_func(&mut self, _node: &ExternFunc) {}
    fn visit_extern_block(&mut self, _node: &ExternBlock) {}
    fn visit_binary_expression(&mut self, _node: &BinaryExpression) {}
    fn visit_unary_expression(&mut self, _node: &UnaryExpression) {}
    fn visit_cast_expression(&mut self, _node: &CastExpression) {}
    fn visit_function_call(&mut self, _node: &FunctionCall) {}
    fn visit_member_access(&mut self, _node: &MemberAccess) {}
    fn visit_path_access(&mut self, _node: &PathAccess) {}
    fn visit_array_index(&mut self, _node: &ArrayIndex) {}
    fn visit_grouped_expression(&mut self, _node: &GroupedExpression) {}
    fn visit_identifier(&mut self, _node: &Identifier) {}
    fn visit_number_literal(&mut self, _node: &NumberLiteral) {}
    fn visit_string_literal(&mut self, _node: &StringLiteral) {}
    fn visit_boolean_literal(&mut self, _node: &BooleanLiteral) {}
    fn visit_null_literal(&mut self, _node: &NullLiteral) {}
    fn visit_format_string(&mut self, _node: &FormatString) {}
    fn visit_range_expression(&mut self, _node: &RangeExpression) {}
    fn visit_array_literal(&mut self, _node: &ArrayLiteral) {}
    fn visit_struct_literal(&mut self, _node: &StructLiteral) {}
    fn visit_match_expression(&mut self, _node: &MatchExpression) {}
    fn visit_try_operator(&mut self, _node: &TryOperator) {}
    fn visit_lambda(&mut self, _node: &Lambda) {}
}



// ==================== Node ====================

pub trait AstNode {
    fn accept(&self, visitor: &mut dyn AstVisitor);
    fn as_any(&self) -> &dyn Any;
}



// ==================== Statement ====================

pub trait Statement: AstNode {
    fn as_statement(&self) -> &dyn Statement;

    fn source_line(&self) -> i32 {
        0
    }

    fn set_source_line(&mut self, _line: i32) {}
}



// ==================== Expression ====================

pub trait Expression: AstNode {
    fn as_expression(&self) -> &dyn Expression;
}



// ==================== Type trait ====================

pub trait Type: AstNode {
    fn get_name(&self) -> &str;
    #[allow(dead_code)]
    fn as_type(&self) -> &dyn Type;
    fn as_type_any(&self) -> &dyn Any;
}



// ==================== BasicType ====================

#[derive(Debug, Clone)]
pub struct BasicType {
    pub name: String,
    pub attributes: Vec<Attribute>,
}



impl BasicType {
    pub fn new(name: impl Into<String>) -> Self {
        BasicType {
            name: name.into(),
            attributes: Vec::new(),
        }
    }
}

impl_attributable!(BasicType);



impl AstNode for BasicType {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_basic_type(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Type for BasicType {
    fn get_name(&self) -> &str {
        &self.name
    }
    fn as_type(&self) -> &dyn Type {
        self
    }
    fn as_type_any(&self) -> &dyn Any {
        self
    }
}



// ==================== ArrayType (完整多维数组支持) ====================

pub struct ArrayType {
    element_type: Box<dyn Type>,       // 元素类型（可以是基本类型或嵌套数组）
    size: Option<Box<dyn Expression>>, // 当前维度的大小
    pub attributes: Vec<Attribute>,
}



impl ArrayType {
    /// 创建一维数组类型（基本类型 + 大小）
    pub fn new_basic(element_name: &str, size: Box<dyn Expression>) -> Self {
        ArrayType {
            element_type: Box::new(BasicType::new(element_name)),
            size: Some(size),
            attributes: Vec::new(),
        }
    }

    /// 创建多维数组类型（嵌套 ArrayType + 大小）
    pub fn new_nested(element_type: Box<dyn Type>, size: Box<dyn Expression>) -> Self {
        ArrayType {
            element_type,
            size: Some(size),
            attributes: Vec::new(),
        }
    }

    /// 获取元素类型（可能是基本类型或嵌套 ArrayType）
    pub fn get_element_type(&self) -> &dyn Type {
        &*self.element_type
    }

    /// 获取当前维度大小表达式
    pub fn get_size(&self) -> Option<&dyn Expression> {
        self.size.as_deref().map(|e| e.as_expression())
    }

    /// 获取基础类型（剥掉所有[]后的最内层类型）
    pub fn get_base_type(&self) -> &dyn Type {
        let mut current: &dyn Type = &*self.element_type;
        while let Some(arr) = current.as_type_any().downcast_ref::<ArrayType>() {
            current = arr.get_element_type();
        }
        current
    }

    /// 获取基础类型名称
    pub fn get_base_type_name(&self) -> &str {
        self.get_base_type().get_name()
    }

    /// 获取数组维度（[]的个数）
    pub fn get_dimension(&self) -> usize {
        let mut dim = 1;
        let mut current: &dyn Type = &*self.element_type;
        while let Some(arr) = current.as_type_any().downcast_ref::<ArrayType>() {
            dim += 1;
            current = arr.get_element_type();
        }
        dim
    }

    /// 判断是否是多维数组
    pub fn is_multi_dimensional(&self) -> bool {
        self.element_type
            .as_type_any()
            .downcast_ref::<ArrayType>()
            .is_some()
    }

    /// 获取完整类型名（如 "int[][]"）
    pub fn get_full_name(&self) -> String {
        let base_name = self.get_base_type_name();
        let dim = self.get_dimension();
        format!("{}{}", base_name, "[]".repeat(dim))
    }
}



impl AstNode for ArrayType {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_array_type(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Type for ArrayType {
    fn get_name(&self) -> &str {
        // 对于数组类型，返回完整类型名不方便，使用 get_full_name
        // 但为了 trait 兼容，返回基础类型名
        self.get_base_type_name()
    }
    fn as_type(&self) -> &dyn Type {
        self
    }
    fn as_type_any(&self) -> &dyn Any {
        self
    }
}

impl_attributable!(ArrayType);



// ==================== PointerType ====================

pub struct ReferenceType {
    pub referent: Box<dyn Type>,
    pub attributes: Vec<Attribute>,
}



impl ReferenceType {
    pub fn new(referent: Box<dyn Type>) -> Self {
        ReferenceType {
            referent,
            attributes: Vec::new(),
        }
    }

    pub fn get_referent(&self) -> &dyn Type {
        &*self.referent
    }
}



impl AstNode for ReferenceType {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_reference_type(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Type for ReferenceType {
    fn get_name(&self) -> &str {
        self.referent.get_name()
    }
    fn as_type(&self) -> &dyn Type {
        self
    }
    fn as_type_any(&self) -> &dyn Any {
        self
    }
}

impl_attributable!(ReferenceType);



pub struct PointerType {
    pub pointee: Box<dyn Type>,
    pub attributes: Vec<Attribute>,
}



impl PointerType {
    pub fn new(pointee: Box<dyn Type>) -> Self {
        PointerType {
            pointee,
            attributes: Vec::new(),
        }
    }

    pub fn get_pointee(&self) -> &dyn Type {
        &*self.pointee
    }
}



impl AstNode for PointerType {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_pointer_type(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Type for PointerType {
    fn get_name(&self) -> &str {
        self.pointee.get_name()
    }
    fn as_type(&self) -> &dyn Type {
        self
    }
    fn as_type_any(&self) -> &dyn Any {
        self
    }
}

impl_attributable!(PointerType);



// ==================== NullableType ====================

pub struct NullableType {
    pub inner_type: Box<dyn Type>,
    pub attributes: Vec<Attribute>,
}



impl NullableType {
    pub fn new(inner_type: Box<dyn Type>) -> Self {
        NullableType {
            inner_type,
            attributes: Vec::new(),
        }
    }

    pub fn get_inner_type(&self) -> &dyn Type {
        &*self.inner_type
    }
}

impl_attributable!(NullableType);



impl AstNode for NullableType {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_basic_type(
            self.inner_type
                .as_any()
                .downcast_ref::<BasicType>()
                .unwrap_or_else(|| {
                    panic!("NullableType inner must be BasicType");
                }),
        );
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Type for NullableType {
    fn get_name(&self) -> &str {
        self.inner_type.get_name()
    }
    fn as_type(&self) -> &dyn Type {
        self
    }
    fn as_type_any(&self) -> &dyn Any {
        self
    }
}



// ==================== FunctionType ====================
//
// A first-class function type, written `func(T1, T2): R`. Used as the type
// of callback parameters (e.g. `f: func(T): U` in Option::map). The semantic
// analyser preserves its parameter and return types so indirect calls can be
// checked and lowered with the correct ABI.

pub struct FunctionType {
    param_types: Vec<Box<dyn Type>>,
    return_type: Option<Box<dyn Type>>,
    pub attributes: Vec<Attribute>,
}



impl FunctionType {
    pub fn new(param_types: Vec<Box<dyn Type>>, return_type: Option<Box<dyn Type>>) -> Self {
        FunctionType {
            param_types,
            return_type,
            attributes: Vec::new(),
        }
    }
    pub fn get_param_types(&self) -> Vec<&dyn Type> {
        self.param_types.iter().map(|t| t.as_type()).collect()
    }
    pub fn get_return_type(&self) -> Option<&dyn Type> {
        self.return_type.as_deref().map(|t| t.as_type())
    }
}

impl_attributable!(FunctionType);



impl AstNode for FunctionType {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_function_type(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Type for FunctionType {
    fn get_name(&self) -> &str {
        "func"
    }
    fn as_type(&self) -> &dyn Type {
        self
    }
    fn as_type_any(&self) -> &dyn Any {
        self
    }
}



// ==================== GenericType ====================

pub struct GenericType {
    pub base_name: String,
    pub type_args: Vec<Box<dyn Type>>,
    pub attributes: Vec<Attribute>,
}



impl GenericType {
    pub fn new(base_name: impl Into<String>, type_args: Vec<Box<dyn Type>>) -> Self {
        GenericType {
            base_name: base_name.into(),
            type_args,
            attributes: Vec::new(),
        }
    }
    pub fn get_base_name(&self) -> &str {
        &self.base_name
    }
    pub fn get_type_args(&self) -> &Vec<Box<dyn Type>> {
        &self.type_args
    }
}

impl_attributable!(GenericType);



impl AstNode for GenericType {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_basic_type(
            self.type_args
                .first()
                .map(|t| {
                    t.as_any()
                        .downcast_ref::<BasicType>()
                        .unwrap_or_else(|| panic!("expected BasicType"))
                })
                .unwrap_or_else(|| panic!("expected type arg")),
        );
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Type for GenericType {
    fn get_name(&self) -> &str {
        &self.base_name
    }
    fn as_type(&self) -> &dyn Type {
        self
    }
    fn as_type_any(&self) -> &dyn Any {
        self
    }
}



// ==================== Program ====================

pub struct Program {
    pub statements: Vec<Box<dyn Statement>>,
    /// File-level attributes (`#![attr]`). These propagate to every
    /// top-level statement in the program unless a statement overrides
    /// them with its own `#[attr]`.
    pub attributes: Vec<Attribute>,
}



impl Program {
    pub fn new() -> Self {
        Program {
            statements: Vec::new(),
            attributes: Vec::new(),
        }
    }

    pub fn add_statement(&mut self, stmt: Box<dyn Statement>) {
        self.statements.push(stmt);
    }

    pub fn get_statements(&self) -> &Vec<Box<dyn Statement>> {
        &self.statements
    }
}



impl Default for Program {
    fn default() -> Self {
        Self::new()
    }
}



impl Attributable for Program {
    fn get_attributes(&self) -> &Vec<Attribute> {
        &self.attributes
    }
    fn set_attributes(&mut self, attrs: Vec<Attribute>) {
        self.attributes = attrs;
    }
}



impl AstNode for Program {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_program(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



// ==================== Block ====================

pub struct Block {
    statements: Vec<Box<dyn Statement>>,
    pub attributes: Vec<Attribute>,
}



impl Block {
    pub fn new() -> Self {
        Block {
            statements: Vec::new(),
            attributes: Vec::new(),
        }
    }

    pub fn add_statement(&mut self, stmt: Box<dyn Statement>) {
        self.statements.push(stmt);
    }

    pub fn get_statements(&self) -> &Vec<Box<dyn Statement>> {
        &self.statements
    }
}



impl Default for Block {
    fn default() -> Self {
        Self::new()
    }
}

impl_attributable!(Block);



impl AstNode for Block {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_block(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for Block {
    fn as_statement(&self) -> &dyn Statement {
        self
    }
}



impl Expression for Block {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}



// ==================== Parameter ====================

pub struct Parameter {
    name: String,
    r#type: Option<Box<dyn Type>>,
    pub attributes: Vec<Attribute>,
}



impl Parameter {
    pub fn new(name: impl Into<String>, r#type: Option<Box<dyn Type>>) -> Self {
        Parameter {
            name: name.into(),
            r#type,
            attributes: Vec::new(),
        }
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn get_type(&self) -> Option<&dyn Type> {
        self.r#type.as_deref()
    }
}

impl_attributable!(Parameter);



impl AstNode for Parameter {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_parameter(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



// ==================== Function ====================

pub struct Function {
    name: String,
    parameters: Option<Vec<Box<Parameter>>>,
    return_type: Option<Box<dyn Type>>,
    body: Option<Box<Block>>,
    generic_params: Vec<String>,
    generic_bounds: Vec<(String, Vec<String>)>,
    pub attributes: Vec<Attribute>,
}



impl Function {
    pub fn new(
        name: impl Into<String>,
        parameters: Option<Vec<Box<Parameter>>>,
        return_type: Option<Box<dyn Type>>,
        body: Option<Box<Block>>,
    ) -> Self {
        Function {
            name: name.into(),
            parameters,
            return_type,
            body,
            generic_params: Vec::new(),
            generic_bounds: Vec::new(),
            attributes: Vec::new(),
        }
    }

    pub fn with_generic_params(mut self, params: Vec<String>) -> Self {
        self.generic_params = params;
        self
    }

    pub fn with_generic_bounds(mut self, bounds: Vec<(String, Vec<String>)>) -> Self {
        self.generic_bounds = bounds;
        self
    }

    pub fn with_attributes(mut self, attrs: Vec<Attribute>) -> Self {
        self.attributes = attrs;
        self
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn get_parameters(&self) -> Option<&Vec<Box<Parameter>>> {
        self.parameters.as_ref()
    }

    pub fn get_generic_params(&self) -> &Vec<String> {
        &self.generic_params
    }

    pub fn get_generic_bounds(&self) -> &[(String, Vec<String>)] {
        &self.generic_bounds
    }

    pub fn get_return_type(&self) -> Option<&dyn Type> {
        self.return_type.as_deref()
    }

    pub fn get_body(&self) -> Option<&Block> {
        self.body.as_deref()
    }

    pub fn get_attributes(&self) -> &Vec<Attribute> {
        &self.attributes
    }
}



impl AstNode for Function {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_function(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl Statement for Function {
    fn as_statement(&self) -> &dyn Statement {
        self
    }
}

impl_attributable!(Function);



// ==================== ExternFunc ====================

pub struct ExternFunc {
    name: String,
    params: Vec<Box<Parameter>>,
    return_type: Option<Box<dyn Type>>,
    is_variadic: bool,
    pub attributes: Vec<Attribute>,
}



impl ExternFunc {
    pub fn new(
        name: impl Into<String>,
        params: Vec<Box<Parameter>>,
        return_type: Option<Box<dyn Type>>,
        is_variadic: bool,
    ) -> Self {
        ExternFunc {
            name: name.into(),
            params,
            return_type,
            is_variadic,
            attributes: Vec::new(),
        }
    }

    pub fn with_attributes(mut self, attrs: Vec<Attribute>) -> Self {
        self.attributes = attrs;
        self
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn get_params(&self) -> &Vec<Box<Parameter>> {
        &self.params
    }

    pub fn get_return_type(&self) -> Option<&dyn Type> {
        self.return_type.as_deref()
    }

    pub fn is_variadic(&self) -> bool {
        self.is_variadic
    }

    pub fn get_attributes(&self) -> &Vec<Attribute> {
        &self.attributes
    }
}



impl AstNode for ExternFunc {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_extern_func(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for ExternFunc {
    fn as_statement(&self) -> &dyn Statement {
        self
    }
}

impl_attributable!(ExternFunc);



// ==================== ExternBlock ====================

pub struct ExternBlock {
    library: Option<String>,
    functions: Vec<ExternFunc>,
    pub attributes: Vec<Attribute>,
}



impl ExternBlock {
    pub fn new(library: Option<String>, functions: Vec<ExternFunc>) -> Self {
        ExternBlock {
            library,
            functions,
            attributes: Vec::new(),
        }
    }

    pub fn with_attributes(mut self, attrs: Vec<Attribute>) -> Self {
        self.attributes = attrs;
        self
    }

    pub fn get_library(&self) -> Option<&str> {
        self.library.as_deref()
    }

    pub fn get_functions(&self) -> &Vec<ExternFunc> {
        &self.functions
    }

    pub fn get_attributes(&self) -> &Vec<Attribute> {
        &self.attributes
    }
}



impl AstNode for ExternBlock {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_extern_block(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for ExternBlock {
    fn as_statement(&self) -> &dyn Statement {
        self
    }
}

impl_attributable!(ExternBlock);



// ==================== ImportStatement ====================

pub struct ImportStatement {
    path: Vec<String>,
    alias: Option<String>,
    pub attributes: Vec<Attribute>,
}



impl ImportStatement {
    pub fn new(path: Vec<String>, alias: Option<String>) -> Self {
        ImportStatement {
            path,
            alias,
            attributes: Vec::new(),
        }
    }

    pub fn get_path(&self) -> &Vec<String> {
        &self.path
    }

    pub fn get_alias(&self) -> Option<&str> {
        self.alias.as_deref()
    }

    pub fn get_module_name(&self) -> String {
        self.path.join("::")
    }
}

impl_attributable!(ImportStatement);



impl AstNode for ImportStatement {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_import_statement(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for ImportStatement {
    fn as_statement(&self) -> &dyn Statement {
        self
    }
}



// ==================== FromImportStatement ====================

/// `from module import member1, member2, ...;`
///
/// Imports specific members from a module into the current scope as bare
/// names, so they can be called without the `module::` qualifier.
pub struct FromImportStatement {
    module: String,
    members: Vec<(String, Option<String>)>,
    wildcard: bool,
    pub attributes: Vec<Attribute>,
}



impl FromImportStatement {
    pub fn new(module: String, members: Vec<(String, Option<String>)>, wildcard: bool) -> Self {
        FromImportStatement {
            module,
            members,
            wildcard,
            attributes: Vec::new(),
        }
    }

    pub fn get_module(&self) -> &str {
        &self.module
    }

    pub fn get_members(&self) -> &[(String, Option<String>)] {
        &self.members
    }

    pub fn is_wildcard(&self) -> bool {
        self.wildcard
    }
}

impl_attributable!(FromImportStatement);



impl AstNode for FromImportStatement {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_from_import_statement(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for FromImportStatement {
    fn as_statement(&self) -> &dyn Statement {
        self
    }
}



// ==================== ExportStatement ====================

pub struct ExportStatement {
    names: Vec<String>,
    pub attributes: Vec<Attribute>,
}



impl ExportStatement {
    pub fn new(names: Vec<String>) -> Self {
        ExportStatement {
            names,
            attributes: Vec::new(),
        }
    }

    pub fn get_names(&self) -> &Vec<String> {
        &self.names
    }
}

impl_attributable!(ExportStatement);



impl AstNode for ExportStatement {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_export_statement(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for ExportStatement {
    fn as_statement(&self) -> &dyn Statement {
        self
    }
}



// ==================== StructDefinition ====================

pub struct StructField {
    pub name: String,
    pub field_type: Option<Box<dyn Type>>,
    pub attributes: Vec<Attribute>,
}



impl StructField {
    pub fn new(name: impl Into<String>, field_type: Option<Box<dyn Type>>) -> Self {
        StructField {
            name: name.into(),
            field_type,
            attributes: Vec::new(),
        }
    }
}

impl_attributable!(StructField);



pub struct StructDefinition {
    name: String,
    fields: Vec<StructField>,
    generic_params: Vec<String>,
    pub attributes: Vec<Attribute>,
}



impl StructDefinition {
    pub fn new(
        name: impl Into<String>,
        fields: Vec<StructField>,
        generic_params: Vec<String>,
    ) -> Self {
        StructDefinition {
            name: name.into(),
            fields,
            generic_params,
            attributes: Vec::new(),
        }
    }

    pub fn with_attributes(mut self, attrs: Vec<Attribute>) -> Self {
        self.attributes = attrs;
        self
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }
    pub fn get_fields(&self) -> &Vec<StructField> {
        &self.fields
    }
    pub fn get_generic_params(&self) -> &Vec<String> {
        &self.generic_params
    }
    pub fn get_attributes(&self) -> &Vec<Attribute> {
        &self.attributes
    }
}



impl AstNode for StructDefinition {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_struct_definition(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for StructDefinition {
    fn as_statement(&self) -> &dyn Statement {
        self
    }
}

impl_attributable!(StructDefinition);



// ==================== ImplBlock ====================

pub enum ImplItem {
    Method(Box<Function>),
    Convert(Box<Function>),
}



pub struct ImplBlock {
    struct_name: String,
    trait_name: Option<String>,
    generic_params: Vec<String>,
    items: Vec<ImplItem>,
    pub attributes: Vec<Attribute>,
}



impl ImplBlock {
    pub fn new(
        struct_name: impl Into<String>,
        generic_params: Vec<String>,
        items: Vec<ImplItem>,
    ) -> Self {
        ImplBlock {
            struct_name: struct_name.into(),
            trait_name: None,
            generic_params,
            items,
            attributes: Vec::new(),
        }
    }

    pub fn with_trait(mut self, trait_name: impl Into<String>) -> Self {
        self.trait_name = Some(trait_name.into());
        self
    }

    pub fn with_attributes(mut self, attrs: Vec<Attribute>) -> Self {
        self.attributes = attrs;
        self
    }
    pub fn get_struct_name(&self) -> &str {
        &self.struct_name
    }
    pub fn get_trait_name(&self) -> Option<&str> {
        self.trait_name.as_deref()
    }
    pub fn get_generic_params(&self) -> &Vec<String> {
        &self.generic_params
    }
    pub fn get_items(&self) -> &Vec<ImplItem> {
        &self.items
    }
    pub fn get_attributes(&self) -> &Vec<Attribute> {
        &self.attributes
    }
}



impl AstNode for ImplBlock {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_impl_block(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for ImplBlock {
    fn as_statement(&self) -> &dyn Statement {
        self
    }
}

impl_attributable!(ImplBlock);



// ==================== TraitDefinition ====================

pub struct TraitMethod {
    pub name: String,
    pub parameters: Vec<Box<Parameter>>,
    pub return_type: Option<Box<dyn Type>>,
    pub attributes: Vec<Attribute>,
}



impl TraitMethod {
    pub fn new(
        name: impl Into<String>,
        parameters: Vec<Box<Parameter>>,
        return_type: Option<Box<dyn Type>>,
    ) -> Self {
        TraitMethod {
            name: name.into(),
            parameters,
            return_type,
            attributes: Vec::new(),
        }
    }
}

impl_attributable!(TraitMethod);



pub struct TraitDefinition {
    name: String,
    methods: Vec<TraitMethod>,
    generic_params: Vec<String>,
    pub attributes: Vec<Attribute>,
}



impl TraitDefinition {
    pub fn new(
        name: impl Into<String>,
        methods: Vec<TraitMethod>,
        generic_params: Vec<String>,
    ) -> Self {
        TraitDefinition {
            name: name.into(),
            methods,
            generic_params,
            attributes: Vec::new(),
        }
    }

    pub fn with_attributes(mut self, attrs: Vec<Attribute>) -> Self {
        self.attributes = attrs;
        self
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }
    pub fn get_methods(&self) -> &Vec<TraitMethod> {
        &self.methods
    }
    pub fn get_generic_params(&self) -> &Vec<String> {
        &self.generic_params
    }
    pub fn get_attributes(&self) -> &Vec<Attribute> {
        &self.attributes
    }
}



impl AstNode for TraitDefinition {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_trait_definition(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for TraitDefinition {
    fn as_statement(&self) -> &dyn Statement {
        self
    }
}

impl_attributable!(TraitDefinition);



// ==================== EnumDefinition ====================

/// A single variant of an enum, e.g. `Some(T)`, `Entry(str, int)`, or `None`.
pub struct EnumVariant {
    pub name: String,
    /// Payload types in declaration order. An empty list means a unit variant.
    pub payload_types: Vec<Box<dyn Type>>,
    pub attributes: Vec<Attribute>,
}



impl EnumVariant {
    pub fn new(name: impl Into<String>, payload_types: Vec<Box<dyn Type>>) -> Self {
        EnumVariant {
            name: name.into(),
            payload_types,
            attributes: Vec::new(),
        }
    }
}

impl_attributable!(EnumVariant);



/// An enum definition, lowered to a tagged struct by the semantic analyzer.
///
/// ```gobol
/// enum Option<T> { Some(T), None }
/// enum Result<T, E> { Ok(T), Err(E) }
/// ```
pub struct EnumDefinition {
    name: String,
    generic_params: Vec<String>,
    variants: Vec<EnumVariant>,
    pub attributes: Vec<Attribute>,
}



impl EnumDefinition {
    pub fn new(
        name: impl Into<String>,
        variants: Vec<EnumVariant>,
        generic_params: Vec<String>,
    ) -> Self {
        EnumDefinition {
            name: name.into(),
            variants,
            generic_params,
            attributes: Vec::new(),
        }
    }

    pub fn with_attributes(mut self, attrs: Vec<Attribute>) -> Self {
        self.attributes = attrs;
        self
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }
    pub fn get_variants(&self) -> &Vec<EnumVariant> {
        &self.variants
    }
    pub fn get_generic_params(&self) -> &Vec<String> {
        &self.generic_params
    }
    pub fn get_attributes(&self) -> &Vec<Attribute> {
        &self.attributes
    }
}



impl AstNode for EnumDefinition {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_enum_definition(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for EnumDefinition {
    fn as_statement(&self) -> &dyn Statement {
        self
    }
}

impl_attributable!(EnumDefinition);



// ==================== IfStatement ====================

pub struct IfStatement {
    condition: Option<Box<dyn Expression>>,
    then_branch: Option<Box<dyn Statement>>,
    else_branch: Option<Box<dyn Statement>>,
    pub attributes: Vec<Attribute>,
    source_line: i32,
}



impl IfStatement {
    pub fn new(
        condition: Option<Box<dyn Expression>>,
        then_branch: Option<Box<dyn Statement>>,
        else_branch: Option<Box<dyn Statement>>,
    ) -> Self {
        IfStatement {
            condition,
            then_branch,
            else_branch,
            attributes: Vec::new(),
            source_line: 0,
        }
    }

    pub fn get_condition(&self) -> Option<&dyn Expression> {
        self.condition.as_deref().map(|e| e.as_expression())
    }

    pub fn get_then_branch(&self) -> Option<&dyn Statement> {
        self.then_branch.as_deref().map(|s| s.as_statement())
    }

    pub fn get_else_branch(&self) -> Option<&dyn Statement> {
        self.else_branch.as_deref().map(|s| s.as_statement())
    }
}

impl_attributable!(IfStatement);



impl AstNode for IfStatement {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_if_statement(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for IfStatement {
    fn as_statement(&self) -> &dyn Statement {
        self
    }

    fn source_line(&self) -> i32 {
        self.source_line
    }

    fn set_source_line(&mut self, line: i32) {
        self.source_line = line;
    }
}



impl Expression for IfStatement {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}



// ==================== WhileStatement ====================

pub struct WhileStatement {
    condition: Option<Box<dyn Expression>>,
    body: Option<Box<dyn Statement>>,
    pub attributes: Vec<Attribute>,
    source_line: i32,
}



impl WhileStatement {
    pub fn new(condition: Option<Box<dyn Expression>>, body: Option<Box<dyn Statement>>) -> Self {
        WhileStatement {
            condition,
            body,
            attributes: Vec::new(),
            source_line: 0,
        }
    }

    pub fn get_condition(&self) -> Option<&dyn Expression> {
        self.condition.as_deref().map(|e| e.as_expression())
    }

    pub fn get_body(&self) -> Option<&dyn Statement> {
        self.body.as_deref().map(|s| s.as_statement())
    }
}

impl_attributable!(WhileStatement);



impl AstNode for WhileStatement {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_while_statement(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for WhileStatement {
    fn as_statement(&self) -> &dyn Statement {
        self
    }

    fn source_line(&self) -> i32 {
        self.source_line
    }

    fn set_source_line(&mut self, line: i32) {
        self.source_line = line;
    }
}



// ==================== ForStatement ====================

pub struct ForStatement {
    loop_variables: Vec<String>,
    iterable: Option<Box<dyn Expression>>,
    body: Option<Box<Block>>,
    pub attributes: Vec<Attribute>,
    source_line: i32,
}



impl ForStatement {
    pub fn new(
        loop_variable: impl Into<String>,
        iterable: Option<Box<dyn Expression>>,
        body: Option<Box<Block>>,
    ) -> Self {
        ForStatement {
            loop_variables: vec![loop_variable.into()],
            iterable,
            body,
            attributes: Vec::new(),
            source_line: 0,
        }
    }

    pub fn new_multi(
        loop_variables: Vec<String>,
        iterable: Option<Box<dyn Expression>>,
        body: Option<Box<Block>>,
    ) -> Self {
        ForStatement {
            loop_variables,
            iterable,
            body,
            attributes: Vec::new(),
            source_line: 0,
        }
    }

    pub fn get_loop_variable(&self) -> &str {
        &self.loop_variables[0]
    }

    pub fn get_loop_variables(&self) -> &Vec<String> {
        &self.loop_variables
    }

    pub fn get_iterable(&self) -> Option<&dyn Expression> {
        self.iterable.as_deref().map(|e| e.as_expression())
    }

    pub fn get_body(&self) -> Option<&Block> {
        self.body.as_deref()
    }
}

impl_attributable!(ForStatement);



impl AstNode for ForStatement {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_for_statement(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for ForStatement {
    fn as_statement(&self) -> &dyn Statement {
        self
    }

    fn source_line(&self) -> i32 {
        self.source_line
    }

    fn set_source_line(&mut self, line: i32) {
        self.source_line = line;
    }
}

// ==================== ReturnStatement ====================

pub struct ReturnStatement {
    value: Option<Box<dyn Expression>>,
    pub attributes: Vec<Attribute>,
    source_line: i32,
}



impl ReturnStatement {
    pub fn new(value: Option<Box<dyn Expression>>) -> Self {
        ReturnStatement {
            value,
            attributes: Vec::new(),
            source_line: 0,
        }
    }

    pub fn get_value(&self) -> Option<&dyn Expression> {
        self.value.as_deref().map(|e| e.as_expression())
    }
}

impl_attributable!(ReturnStatement);



impl AstNode for ReturnStatement {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_return_statement(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for ReturnStatement {
    fn as_statement(&self) -> &dyn Statement {
        self
    }

    fn source_line(&self) -> i32 {
        self.source_line
    }

    fn set_source_line(&mut self, line: i32) {
        self.source_line = line;
    }
}



// ==================== BreakStatement ====================

pub struct BreakStatement {
    pub attributes: Vec<Attribute>,
    source_line: i32,
}



impl BreakStatement {
    pub fn new() -> Self {
        BreakStatement {
            attributes: Vec::new(),
            source_line: 0,
        }
    }
}



impl Default for BreakStatement {
    fn default() -> Self {
        Self::new()
    }
}

impl_attributable!(BreakStatement);



impl AstNode for BreakStatement {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_break_statement(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for BreakStatement {
    fn as_statement(&self) -> &dyn Statement {
        self
    }

    fn source_line(&self) -> i32 {
        self.source_line
    }

    fn set_source_line(&mut self, line: i32) {
        self.source_line = line;
    }
}



// ==================== ContinueStatement ====================

pub struct ContinueStatement {
    pub attributes: Vec<Attribute>,
    source_line: i32,
}



impl ContinueStatement {
    pub fn new() -> Self {
        ContinueStatement {
            attributes: Vec::new(),
            source_line: 0,
        }
    }
}



impl Default for ContinueStatement {
    fn default() -> Self {
        Self::new()
    }
}

impl_attributable!(ContinueStatement);



impl AstNode for ContinueStatement {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_continue_statement(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for ContinueStatement {
    fn as_statement(&self) -> &dyn Statement {
        self
    }

    fn source_line(&self) -> i32 {
        self.source_line
    }

    fn set_source_line(&mut self, line: i32) {
        self.source_line = line;
    }
}



// ==================== Declaration ====================

pub struct Declaration {
    keyword: String,
    name: String,
    r#type: Option<Box<dyn Type>>,
    initializer: Option<Box<dyn Expression>>,
    pub attributes: Vec<Attribute>,
    source_line: i32,
}



impl Declaration {
    pub fn new(
        keyword: impl Into<String>,
        name: impl Into<String>,
        r#type: Option<Box<dyn Type>>,
        initializer: Option<Box<dyn Expression>>,
    ) -> Self {
        Declaration {
            keyword: keyword.into(),
            name: name.into(),
            r#type,
            initializer,
            attributes: Vec::new(),
            source_line: 0,
        }
    }

    pub fn get_keyword(&self) -> &str {
        &self.keyword
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn get_type(&self) -> Option<&dyn Type> {
        self.r#type.as_deref()
    }

    pub fn get_initializer(&self) -> Option<&dyn Expression> {
        self.initializer.as_deref().map(|e| e.as_expression())
    }
}

impl_attributable!(Declaration);



impl AstNode for Declaration {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_declaration(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for Declaration {
    fn as_statement(&self) -> &dyn Statement {
        self
    }

    fn source_line(&self) -> i32 {
        self.source_line
    }

    fn set_source_line(&mut self, line: i32) {
        self.source_line = line;
    }
}



// ==================== ExpressionStatement ====================

pub struct ExpressionStatement {
    expression: Option<Box<dyn Expression>>,
    pub tail: bool, // true if no semicolon follows (block return value)
    pub attributes: Vec<Attribute>,
    source_line: i32,
}



impl ExpressionStatement {
    pub fn new(expression: Option<Box<dyn Expression>>) -> Self {
        ExpressionStatement {
            expression,
            tail: false,
            attributes: Vec::new(),
            source_line: 0,
        }
    }

    pub fn new_tail(expression: Option<Box<dyn Expression>>) -> Self {
        ExpressionStatement {
            expression,
            tail: true,
            attributes: Vec::new(),
            source_line: 0,
        }
    }

    pub fn get_expression(&self) -> Option<&dyn Expression> {
        self.expression.as_deref().map(|e| e.as_expression())
    }
}

impl_attributable!(ExpressionStatement);



impl AstNode for ExpressionStatement {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_expression_statement(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for ExpressionStatement {
    fn as_statement(&self) -> &dyn Statement {
        self
    }

    fn source_line(&self) -> i32 {
        self.source_line
    }

    fn set_source_line(&mut self, line: i32) {
        self.source_line = line;
    }
}



// ==================== BinaryExpression ====================

pub struct BinaryExpression {
    left: Option<Box<dyn Expression>>,
    op: String,
    right: Option<Box<dyn Expression>>,
    pub attributes: Vec<Attribute>,
}



impl BinaryExpression {
    pub fn new(
        left: Option<Box<dyn Expression>>,
        op: impl Into<String>,
        right: Option<Box<dyn Expression>>,
    ) -> Self {
        BinaryExpression {
            left,
            op: op.into(),
            right,
            attributes: Vec::new(),
        }
    }

    pub fn get_left(&self) -> Option<&dyn Expression> {
        self.left.as_deref().map(|e| e.as_expression())
    }

    pub fn get_operator(&self) -> &str {
        &self.op
    }

    pub fn get_right(&self) -> Option<&dyn Expression> {
        self.right.as_deref().map(|e| e.as_expression())
    }
}

impl_attributable!(BinaryExpression);



impl AstNode for BinaryExpression {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_binary_expression(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for BinaryExpression {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}



// ==================== UnaryExpression ====================

pub struct UnaryExpression {
    op: String,
    operand: Option<Box<dyn Expression>>,
    pub attributes: Vec<Attribute>,
}



impl UnaryExpression {
    pub fn new(op: impl Into<String>, operand: Option<Box<dyn Expression>>) -> Self {
        UnaryExpression {
            op: op.into(),
            operand,
            attributes: Vec::new(),
        }
    }

    pub fn get_operator(&self) -> &str {
        &self.op
    }

    pub fn get_operand(&self) -> Option<&dyn Expression> {
        self.operand.as_deref().map(|e| e.as_expression())
    }
}

impl_attributable!(UnaryExpression);



impl AstNode for UnaryExpression {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_unary_expression(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for UnaryExpression {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}



// ==================== CastExpression ====================

pub struct CastExpression {
    expression: Option<Box<dyn Expression>>,
    target_type: Box<dyn Type>,
    pub attributes: Vec<Attribute>,
}



impl CastExpression {
    pub fn new(expression: Option<Box<dyn Expression>>, target_type: Box<dyn Type>) -> Self {
        CastExpression {
            expression,
            target_type,
            attributes: Vec::new(),
        }
    }

    pub fn get_expression(&self) -> Option<&dyn Expression> {
        self.expression.as_deref().map(|e| e.as_expression())
    }

    pub fn get_target_type(&self) -> &dyn Type {
        &*self.target_type
    }
}

impl_attributable!(CastExpression);



impl AstNode for CastExpression {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_cast_expression(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for CastExpression {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}



// ==================== FunctionCall ====================

pub struct FunctionCall {
    callee: Option<Box<dyn Expression>>,
    arguments: Option<Vec<Box<dyn Expression>>>,
    pub attributes: Vec<Attribute>,
}



impl FunctionCall {
    pub fn new(
        callee: Option<Box<dyn Expression>>,
        arguments: Option<Vec<Box<dyn Expression>>>,
    ) -> Self {
        FunctionCall {
            callee,
            arguments,
            attributes: Vec::new(),
        }
    }

    pub fn get_callee(&self) -> Option<&dyn Expression> {
        self.callee.as_deref().map(|e| e.as_expression())
    }

    pub fn get_arguments(&self) -> Option<&Vec<Box<dyn Expression>>> {
        self.arguments.as_ref()
    }
}

impl_attributable!(FunctionCall);



impl AstNode for FunctionCall {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_function_call(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for FunctionCall {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}



// ==================== Lambda ====================

/// A lambda (anonymous function) expression.
/// Syntax: `lambda<GenericParams>(params): ReturnType { body }`
/// Lambdas can capture `var` variables from the enclosing scope.
pub struct Lambda {
    parameters: Option<Vec<Box<Parameter>>>,
    return_type: Option<Box<dyn Type>>,
    body: Box<Block>,
    generic_params: Vec<String>,
    pub attributes: Vec<Attribute>,
}



impl Lambda {
    pub fn new(
        parameters: Option<Vec<Box<Parameter>>>,
        return_type: Option<Box<dyn Type>>,
        body: Box<Block>,
    ) -> Self {
        Lambda {
            parameters,
            return_type,
            body,
            generic_params: Vec::new(),
            attributes: Vec::new(),
        }
    }

    pub fn with_generic_params(mut self, params: Vec<String>) -> Self {
        self.generic_params = params;
        self
    }

    pub fn get_parameters(&self) -> Option<&Vec<Box<Parameter>>> {
        self.parameters.as_ref()
    }

    pub fn get_return_type(&self) -> Option<&dyn Type> {
        self.return_type.as_deref()
    }

    pub fn get_body(&self) -> &Block {
        &self.body
    }

    pub fn get_generic_params(&self) -> &Vec<String> {
        &self.generic_params
    }
}



impl AstNode for Lambda {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_lambda(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for Lambda {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}

impl_attributable!(Lambda);



// ==================== PathAccess ====================

/// Namespace path access using `::` separator (e.g. `std::io::println`).
/// `path` holds the namespace segments, `member` is the final identifier.
pub struct PathAccess {
    pub path: Vec<String>,
    pub member: String,
    pub attributes: Vec<Attribute>,
}



impl PathAccess {
    pub fn new(path: Vec<String>, member: impl Into<String>) -> Self {
        PathAccess {
            path,
            member: member.into(),
            attributes: Vec::new(),
        }
    }

    /// Returns the full qualified name like "std::io::println".
    pub fn get_full_name(&self) -> String {
        let mut parts = self.path.clone();
        parts.push(self.member.clone());
        parts.join("::")
    }

    pub fn get_path(&self) -> &Vec<String> {
        &self.path
    }
    pub fn get_member(&self) -> &str {
        &self.member
    }
}

impl_attributable!(PathAccess);



impl AstNode for PathAccess {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_path_access(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for PathAccess {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}



// ==================== MemberAccess ====================

pub struct MemberAccess {
    object: Option<Box<dyn Expression>>,
    member: String,
    pub attributes: Vec<Attribute>,
}



impl MemberAccess {
    pub fn new(object: Option<Box<dyn Expression>>, member: impl Into<String>) -> Self {
        MemberAccess {
            object,
            member: member.into(),
            attributes: Vec::new(),
        }
    }

    pub fn get_object(&self) -> Option<&dyn Expression> {
        self.object.as_deref().map(|e| e.as_expression())
    }

    pub fn get_member(&self) -> &str {
        &self.member
    }
}

impl_attributable!(MemberAccess);



impl AstNode for MemberAccess {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_member_access(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for MemberAccess {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}



// ==================== ArrayIndex ====================

pub struct ArrayIndex {
    array: Option<Box<dyn Expression>>,
    index: Option<Box<dyn Expression>>,
    pub attributes: Vec<Attribute>,
}



impl ArrayIndex {
    pub fn new(array: Option<Box<dyn Expression>>, index: Option<Box<dyn Expression>>) -> Self {
        ArrayIndex {
            array,
            index,
            attributes: Vec::new(),
        }
    }

    pub fn get_array(&self) -> Option<&dyn Expression> {
        self.array.as_deref().map(|e| e.as_expression())
    }

    pub fn get_index(&self) -> Option<&dyn Expression> {
        self.index.as_deref().map(|e| e.as_expression())
    }
}



impl AstNode for ArrayIndex {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_array_index(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for ArrayIndex {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}

impl_attributable!(ArrayIndex);



// ==================== GroupedExpression ====================

pub struct GroupedExpression {
    expression: Option<Box<dyn Expression>>,
    pub attributes: Vec<Attribute>,
}



impl GroupedExpression {
    pub fn new(expression: Option<Box<dyn Expression>>) -> Self {
        GroupedExpression {
            expression,
            attributes: Vec::new(),
        }
    }

    pub fn get_expression(&self) -> Option<&dyn Expression> {
        self.expression.as_deref().map(|e| e.as_expression())
    }
}

impl_attributable!(GroupedExpression);



impl AstNode for GroupedExpression {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_grouped_expression(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for GroupedExpression {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}



// ==================== Identifier ====================

pub struct Identifier {
    name: String,
    pub attributes: Vec<Attribute>,
}



impl Identifier {
    pub fn new(name: impl Into<String>) -> Self {
        Identifier {
            name: name.into(),
            attributes: Vec::new(),
        }
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }
}

impl_attributable!(Identifier);



impl AstNode for Identifier {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_identifier(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for Identifier {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}



// ==================== NumberLiteral ====================

pub struct NumberLiteral {
    value: f64,
    is_float: bool,
    pub attributes: Vec<Attribute>,
}



impl NumberLiteral {
    pub fn new(value: f64) -> Self {
        NumberLiteral {
            value,
            is_float: false,
            attributes: Vec::new(),
        }
    }

    pub fn new_float(value: f64) -> Self {
        NumberLiteral {
            value,
            is_float: true,
            attributes: Vec::new(),
        }
    }

    pub fn get_value(&self) -> f64 {
        self.value
    }

    pub fn is_float_literal(&self) -> bool {
        self.is_float
    }
}

impl_attributable!(NumberLiteral);

impl AstNode for NumberLiteral {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_number_literal(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for NumberLiteral {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}



// ==================== StringLiteral ====================

pub struct StringLiteral {
    value: String,
    pub attributes: Vec<Attribute>,
}



impl StringLiteral {
    pub fn new(value: impl Into<String>) -> Self {
        let value: String = value.into();
        let mut res = String::new();
        let chars: Vec<char> = value.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '\\' && i + 1 < chars.len() {
                match chars[i + 1] {
                    'n' => {
                        res.push('\n');
                        i += 1;
                    }
                    'r' => {
                        res.push('\r');
                        i += 1;
                    }
                    't' => {
                        res.push('\t');
                        i += 1;
                    }
                    '\\' => {
                        res.push('\\');
                        i += 1;
                    }
                    '"' => {
                        res.push('"');
                        i += 1;
                    }
                    '\'' => {
                        res.push('\'');
                        i += 1;
                    }
                    '0' => {
                        res.push('\0');
                        i += 1;
                    }
                    _ => {
                        res.push('\\');
                        res.push(chars[i + 1]);
                        i += 1;
                    }
                }
            } else {
                res.push(chars[i]);
            }
            i += 1;
        }
        StringLiteral {
            value: res,
            attributes: Vec::new(),
        }
    }

    pub fn get_value(&self) -> &str {
        &self.value
    }
}

impl_attributable!(StringLiteral);



impl AstNode for StringLiteral {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_string_literal(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for StringLiteral {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}



// ==================== BooleanLiteral ====================

pub struct BooleanLiteral {
    value: bool,
    pub attributes: Vec<Attribute>,
}



impl BooleanLiteral {
    pub fn new(value: bool) -> Self {
        BooleanLiteral {
            value,
            attributes: Vec::new(),
        }
    }

    pub fn get_value(&self) -> bool {
        self.value
    }
}

impl_attributable!(BooleanLiteral);



impl AstNode for BooleanLiteral {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_boolean_literal(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for BooleanLiteral {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}



// ==================== NullLiteral ====================

pub struct NullLiteral {
    pub attributes: Vec<Attribute>,
}



impl NullLiteral {
    pub fn new() -> Self {
        NullLiteral {
            attributes: Vec::new(),
        }
    }
}



impl Default for NullLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl_attributable!(NullLiteral);



impl AstNode for NullLiteral {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_null_literal(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for NullLiteral {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}



// ==================== FormatString ====================

pub struct VariablePosition {
    pub pos_in_value: i32,
    pub value: Option<Box<dyn Expression>>,
    pub attributes: Vec<Attribute>,
}



impl Clone for VariablePosition {
    fn clone(&self) -> Self {
        VariablePosition {
            pos_in_value: self.pos_in_value,
            value: None, // Can't clone dyn Expression
            attributes: Vec::new(),
        }
    }
}

impl_attributable!(VariablePosition);



pub struct FormatString {
    value: String,
    variables: Vec<VariablePosition>,
    pub attributes: Vec<Attribute>,
}



impl FormatString {
    pub fn new(value: impl Into<String>) -> Self {
        let value: String = value.into();

        // Build the final (escape-processed) string `res` AND record every
        // interpolation `{var}` position *in `res` itself*, so that
        // `VariablePosition.pos_in_value` matches the string returned by
        // `get_value()`. Before this fix, positions were recorded against the
        // raw source while the value was the escape-processed string; any
        // multi-char escape (e.g. `\n`) earlier than an interpolation shifted
        // every `pos_in_value` by one, corrupting the concatenation in
        // `IRBuilder::visit_format_string` (e.g. `{result}` → `{3esult}`).
        let mut res = String::new();
        let mut variables = Vec::new();
        let chars: Vec<char> = value.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            // `{{` → `{`, `}}` → `}` (format-string literal brace escape).
            if c == '{' && i + 1 < chars.len() && chars[i + 1] == '{' {
                res.push('{');
                i += 2;
                continue;
            }
            if c == '}' && i + 1 < chars.len() && chars[i + 1] == '}' {
                res.push('}');
                i += 2;
                continue;
            }
            // Escapes turn multiple physical chars into one output char, so
            // they keep exactly one slot in `res`. Consume both `\` and its
            // target (`i += 2`) — consuming only `\` would let the following
            // `'n'` be appended again as a plain character.
            if c == '\\' && i + 1 < chars.len() {
                match chars[i + 1] {
                    'n' => {
                        res.push('\n');
                        i += 1;
                    }
                    'r' => {
                        res.push('\r');
                        i += 1;
                    }
                    't' => {
                        res.push('\t');
                        i += 1;
                    }
                    '\\' => {
                        res.push('\\');
                        i += 1;
                    }
                    '"' => {
                        res.push('"');
                        i += 1;
                    }
                    '\'' => {
                        res.push('\'');
                        i += 1;
                    }
                    '0' => {
                        res.push('\0');
                        i += 1;
                    }
                    // Unknown escape: keep the backslash; the following char is
                    // handled by the next iteration (matches prior behaviour).
                    _ => {
                        res.push(c);
                        i += 1;
                        continue;
                    }
                }
                i += 2;
                continue;
            }
            if c == '{' {
                // Open an interpolation slot. Push the brace into `res` first
                // so `pos_in_value` indexes into `res`.
                let start = res.len();
                res.push('{');
                let mut var_name = String::new();
                let mut closed = false;
                i += 1;
                // Consume until the matching close brace, counting nested
                // braces so `{(a) + (b)}` works.
                let mut depth = 1;
                while i < chars.len() {
                    let cc = chars[i];
                    if cc == '{' {
                        depth += 1;
                        res.push(cc);
                        var_name.push(cc);
                    } else if cc == '}' {
                        depth -= 1;
                        if depth == 0 {
                            res.push(cc);
                            closed = true;
                            i += 1;
                            break;
                        }
                        res.push(cc);
                        var_name.push(cc);
                    } else {
                        res.push(cc);
                        var_name.push(cc);
                    }
                    i += 1;
                }
                if closed {
                    let var_name = var_name.trim();
                    if !var_name.is_empty()
                        && let Some(e) = FormatString::parse_value(var_name)
                    {
                        variables.push(VariablePosition {
                            pos_in_value: start as i32,
                            value: Some(e),
                            attributes: Vec::new(),
                        });
                    }
                }
                continue;
            }
            res.push(c);
            i += 1;
        }

        FormatString {
            value: res,
            variables,
            attributes: Vec::new(),
        }
    }

    pub fn get_value(&self) -> &str {
        &self.value
    }

    pub fn get_variables(&self) -> &Vec<VariablePosition> {
        &self.variables
    }

    fn parse_value(var_name: &str) -> Option<Box<dyn Expression>> {
        if var_name.is_empty() {
            return None;
        }
        // Handle unary operators (-, !, +)
        let first = var_name.chars().next().unwrap();
        if first == '-' || first == '!' || first == '+' {
            let op: String = first.into();
            let rest = var_name[first.len_utf8()..].trim();
            if rest.is_empty() {
                return None;
            }
            if let Some(operand) = Self::parse_value(rest) {
                return Some(Box::new(UnaryExpression::new(op, Some(operand))));
            }
            return None;
        }
        if let Some(lit) = Self::try_parse_literal(var_name) {
            return Some(lit);
        }
        Self::parse_expression(var_name)
    }

    fn try_parse_literal(s: &str) -> Option<Box<dyn Expression>> {
        let mut is_number = true;
        let mut has_dot = false;
        for c in s.chars() {
            if c == '.' {
                if has_dot {
                    is_number = false;
                    break;
                }
                has_dot = true;
            } else if !c.is_ascii_digit() {
                is_number = false;
                break;
            }
        }
        if is_number
            && !s.is_empty()
            && let Ok(val) = s.parse::<f64>()
        {
            return Some(Box::new(NumberLiteral::new(val)));
        }
        if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
            let content = &s[1..s.len() - 1];
            return Some(Box::new(StringLiteral::new(content)));
        }
        if s == "true" {
            return Some(Box::new(BooleanLiteral::new(true)));
        }
        if s == "false" {
            return Some(Box::new(BooleanLiteral::new(false)));
        }
        None
    }

    fn parse_expression(expr: &str) -> Option<Box<dyn Expression>> {
        let expr = expr.trim();

        // 处理 new 表达式: new Type(args)
        if expr.starts_with("new ") {
            return Self::parse_new_in_format(&expr[4..]);
        }

        // 处理函数调用: callee(args)
        if let Some((open_idx, close_idx)) = Self::find_matching_parens(expr)
            && close_idx == expr.len() - 1
        {
            let callee_str = expr[..open_idx].trim();
            let args_str = &expr[open_idx + 1..close_idx];

            // Empty callee with parens spanning the whole expression is a
            // pure grouping `(expr)`, not a call — recurse into the inner
            // content so `@"{(x + 1) + (y * 2)}"` parses correctly.
            if callee_str.is_empty() {
                return Self::parse_expression(args_str);
            }

            let callee = Self::parse_expression(callee_str)?;
            let args = Self::parse_arg_list(args_str);
            return Some(Box::new(FunctionCall::new(Some(callee), args)));
        }

        // 二元运算符: 找到深度 0 处优先级最低、最靠右的运算符并在此切分
        // (左结合)。让 `@"{x + 1}"`、`@"{add(x + 1, y * 2)}"` 里的插值
        // 能解析算术/比较表达式。此前只支持标识符/字面量/调用/成员访问，
        // 二元表达式会被静默丢弃，导致 `@"{a + b}"` 输出空值。
        if let Some((op_start, op_end, op)) = Self::find_binary_split(expr) {
            let left = expr[..op_start].trim();
            let right = expr[op_end..].trim();
            if !left.is_empty()
                && !right.is_empty()
                && let (Some(l), Some(r)) = (Self::parse_expression(left), Self::parse_value(right))
            {
                return Some(Box::new(BinaryExpression::new(Some(l), &op, Some(r))));
            }
        }

        // 处理数组索引
        if let Some(last_bracket) = expr.rfind('[')
            && let Some(closing_bracket) = expr[last_bracket..].find(']')
        {
            let closing_pos = last_bracket + closing_bracket;
            if closing_pos == expr.len() - 1 {
                let array_part = &expr[..last_bracket];
                let index_part = &expr[last_bracket + 1..closing_pos];
                let array = Self::parse_expression(array_part);
                let index = Self::parse_value(index_part);
                if let (Some(a), Some(i)) = (array, index) {
                    return Some(Box::new(ArrayIndex::new(Some(a), Some(i))));
                }
                return None;
            }
        }
        // 处理成员访问
        if let Some(last_dot) = expr.rfind('.') {
            let object_part = &expr[..last_dot];
            let member_part = &expr[last_dot + 1..];
            let valid_member = member_part.chars().all(|c| c.is_alphanumeric() || c == '_');
            if valid_member {
                let object = Self::parse_expression(object_part);
                if let Some(o) = object {
                    return Some(Box::new(MemberAccess::new(Some(o), member_part)));
                }
                return None;
            }
        }
        // 处理类型转换: expr as Type
        if let Some(as_pos) = expr.rfind(" as ") {
            let lhs = &expr[..as_pos];
            let type_name = expr[as_pos + 4..].trim();
            if !type_name.is_empty()
                && type_name.chars().all(|c| c.is_alphanumeric() || c == '_')
                && let Some(lhs_expr) = Self::parse_expression(lhs)
            {
                let tp: Box<dyn Type> = Box::new(BasicType::new(type_name));
                return Some(Box::new(CastExpression::new(Some(lhs_expr), tp)));
            }
        }
        // 标识符
        let valid_identifier = !expr.is_empty()
            && (expr.chars().next().unwrap().is_alphabetic() || expr.starts_with('_'))
            && expr.chars().all(|c| c.is_alphanumeric() || c == '_');
        if valid_identifier {
            return Some(Box::new(Identifier::new(expr)));
        }
        None
    }

    fn find_matching_parens(s: &str) -> Option<(usize, usize)> {
        let open = s.find('(')?;
        let mut depth = 0;
        for (i, c) in s[open..].char_indices() {
            if c == '(' {
                depth += 1;
            } else if c == ')' {
                depth -= 1;
                if depth == 0 {
                    return Some((open, open + i));
                }
            }
        }
        None
    }

    /// Precedence of binary operators used inside format-string
    /// interpolations. Lower number = lower precedence = binds looser.
    /// Returns None for non-operators.
    fn fmt_op_prec(op: &str) -> Option<u8> {
        match op {
            "==" | "!=" | "<" | ">" | "<=" | ">=" => Some(1),
            "+" | "-" => Some(2),
            "*" | "/" | "%" => Some(3),
            _ => None,
        }
    }

    /// True if the character before byte index `i` (skipping whitespace) is an
    /// operand terminator (`)`, `]`, digit, identifier char, or closing quote).
    /// Used to distinguish a binary `-`/`+` (e.g. `a - b`) from a unary one
    /// (e.g. `a + -b`), so a leading unary sign isn't misread as subtraction.
    fn prev_is_operand(s: &str, i: usize) -> bool {
        let bytes = s.as_bytes();
        let mut j = i;
        while j > 0 {
            j -= 1;
            let c = bytes[j] as char;
            if c.is_whitespace() {
                continue;
            }
            return matches!(
                c,
                ')' | ']' | '0'..='9' | 'a'..='z' | 'A'..='Z' | '_' | '"'
            );
        }
        false
    }

    /// A found binary operator and its byte span in the source string.
    ///
    /// Scan `expr` (at paren/bracket/brace depth 0, skipping string literals)
    /// for binary operators and return the **rightmost lowest-precedence** one
    /// — the left-associative split point. For `a - b - c` this picks the second
    /// `-`, giving `(a - b) - c`. Returns None if there is no binary operator.
    /// Returns `(op_start, op_end, op)`.
    fn find_binary_split(expr: &str) -> Option<(usize, usize, String)> {
        let bytes = expr.as_bytes();
        let mut depth: i32 = 0;
        // (precedence, op_start, op_end). Lower precedence wins; ties break to
        // the rightmost (later position) for left-associativity.
        let mut best: Option<(u8, usize, usize, String)> = None;
        let mut i = 0;
        while i < bytes.len() {
            let c = bytes[i] as char;
            // Skip over string literals so operators/braces inside them don't
            // affect depth or get matched.
            if c == '"' {
                i += 1;
                while i < bytes.len() {
                    if bytes[i] as char == '\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] as char == '"' {
                        break;
                    }
                    i += 1;
                }
                i += 1; // consume closing quote
                continue;
            }
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
            if depth == 0 && i > 0 && Self::prev_is_operand(expr, i) {
                // Two-character operators first (==, !=, <=, >=).
                if i + 1 < bytes.len()
                    && let Ok(s2) = std::str::from_utf8(&bytes[i..i + 2])
                    && let Some(p) = Self::fmt_op_prec(s2)
                {
                    if best.as_ref().is_none_or(|b| p <= b.0) {
                        best = Some((p, i, i + 2, s2.to_string()));
                    }
                    i += 2;
                    continue;
                }
                let s1 = c.to_string();
                if let Some(p) = Self::fmt_op_prec(&s1)
                    && best.as_ref().is_none_or(|b| p <= b.0)
                {
                    best = Some((p, i, i + 1, s1));
                }
            }
            i += 1;
        }
        best.map(|(_, start, end, op)| (start, end, op))
    }

    fn parse_arg_list(s: &str) -> Option<Vec<Box<dyn Expression>>> {
        if s.trim().is_empty() {
            return Some(Vec::new());
        }
        let mut args = Vec::new();
        let mut depth = 0;
        let mut start = 0;

        for (i, c) in s.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                ',' if depth == 0 => {
                    let arg = s[start..i].trim();
                    if !arg.is_empty()
                        && let Some(expr) = Self::parse_value(arg)
                    {
                        args.push(expr);
                    }
                    start = i + 1;
                }
                _ => {}
            }
        }

        let arg = s[start..].trim();
        if !arg.is_empty()
            && let Some(expr) = Self::parse_value(arg)
        {
            args.push(expr);
        }

        Some(args)
    }

    fn parse_new_in_format(rest: &str) -> Option<Box<dyn Expression>> {
        // "Point(1, 2)" or "Point"
        let rest = rest.trim();
        if let Some((open_idx, close_idx)) = Self::find_matching_parens(rest)
            && close_idx == rest.len() - 1
        {
            let type_name = rest[..open_idx].trim();
            if type_name.is_empty() || !type_name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                return None;
            }
            let args_str = &rest[open_idx + 1..close_idx];
            let args = Self::parse_arg_list(args_str);
            return Some(Box::new(FunctionCall::new(
                Some(Box::new(Identifier::new(type_name))),
                args,
            )));
        }
        // new Type (no args)
        let valid_identifier = !rest.is_empty()
            && (rest.chars().next().unwrap().is_alphabetic() || rest.starts_with('_'))
            && rest.chars().all(|c| c.is_alphanumeric() || c == '_');
        if valid_identifier {
            return Some(Box::new(FunctionCall::new(
                Some(Box::new(Identifier::new(rest))),
                Some(Vec::new()),
            )));
        }
        None
    }
}



impl AstNode for FormatString {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_format_string(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for FormatString {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}

impl_attributable!(FormatString);



// ==================== RangeExpression ====================

pub struct RangeExpression {
    arguments: Vec<Box<dyn Expression>>,
    pub attributes: Vec<Attribute>,
}



impl RangeExpression {
    pub fn new(arguments: Vec<Box<dyn Expression>>) -> Self {
        RangeExpression {
            arguments,
            attributes: Vec::new(),
        }
    }

    pub fn get_arguments(&self) -> &Vec<Box<dyn Expression>> {
        &self.arguments
    }
}

impl_attributable!(RangeExpression);



impl AstNode for RangeExpression {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_range_expression(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for RangeExpression {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}



// ==================== ArrayLiteral ====================

pub struct ArrayLiteral {
    elements: Vec<Box<dyn Expression>>,
    is_tuple: bool,
    pub attributes: Vec<Attribute>,
}



impl ArrayLiteral {
    pub fn new(elements: Vec<Box<dyn Expression>>) -> Self {
        ArrayLiteral {
            elements,
            is_tuple: false,
            attributes: Vec::new(),
        }
    }

    pub fn new_tuple(elements: Vec<Box<dyn Expression>>) -> Self {
        ArrayLiteral {
            elements,
            is_tuple: true,
            attributes: Vec::new(),
        }
    }

    pub fn get_elements(&self) -> &Vec<Box<dyn Expression>> {
        &self.elements
    }

    pub fn is_tuple(&self) -> bool {
        self.is_tuple
    }
}

impl_attributable!(ArrayLiteral);



impl AstNode for ArrayLiteral {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_array_literal(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for ArrayLiteral {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}



// ==================== StructFieldInit ====================

pub enum StructFieldInit {
    /// Named field: `x: 10`
    Named {
        name: String,
        value: Box<dyn Expression>,
    },
    /// Positional field: `10` (matched to field by position)
    Positional(Box<dyn Expression>),
}



// ==================== StructLiteral ====================

pub struct StructLiteral {
    type_name: String,
    fields: Vec<StructFieldInit>,
    pub attributes: Vec<Attribute>,
}



impl StructLiteral {
    pub fn new(type_name: impl Into<String>, fields: Vec<StructFieldInit>) -> Self {
        StructLiteral {
            type_name: type_name.into(),
            fields,
            attributes: Vec::new(),
        }
    }

    pub fn get_type_name(&self) -> &str {
        &self.type_name
    }

    pub fn get_fields(&self) -> &Vec<StructFieldInit> {
        &self.fields
    }
}



impl AstNode for StructLiteral {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_struct_literal(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for StructLiteral {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}

impl_attributable!(StructLiteral);

// ==================== MatchPattern ====================

pub enum MatchPattern {
    Literal(RtValueSimple),
    Wildcard,
    Variable(String),
    EnumVariant {
        enum_name: String,
        variant_name: String,
        variant_index: i32,
        payloads: Vec<MatchPattern>,
    },
}



#[derive(Debug, Clone)]
pub enum RtValueSimple {
    Int(i64),
    FloatStr(String),
    Str(String),
    Bool(bool),
}



// ==================== MatchArm ====================

pub struct MatchArm {
    pub pattern: MatchPattern,
    pub body: Option<Box<dyn Statement>>,
    pub attributes: Vec<Attribute>,
}



impl MatchArm {
    pub fn new(pattern: MatchPattern, body: Option<Box<dyn Statement>>) -> Self {
        MatchArm {
            pattern,
            body,
            attributes: Vec::new(),
        }
    }
}

impl_attributable!(MatchArm);



// ==================== MatchExpression ====================

pub struct MatchExpression {
    scrutinee: Option<Box<dyn Expression>>,
    arms: Vec<MatchArm>,
    pub attributes: Vec<Attribute>,
}



impl MatchExpression {
    pub fn new(scrutinee: Option<Box<dyn Expression>>, arms: Vec<MatchArm>) -> Self {
        MatchExpression {
            scrutinee,
            arms,
            attributes: Vec::new(),
        }
    }

    pub fn get_scrutinee(&self) -> Option<&dyn Expression> {
        self.scrutinee.as_deref().map(|e| e.as_expression())
    }

    pub fn get_arms(&self) -> &Vec<MatchArm> {
        &self.arms
    }
}



impl AstNode for MatchExpression {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_match_expression(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Statement for MatchExpression {
    fn as_statement(&self) -> &dyn Statement {
        self
    }
}



impl Expression for MatchExpression {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}

impl_attributable!(MatchExpression);



// ==================== TryOperator ====================

/// The `?` postfix operator: `expr?`.
///
/// If `expr` implements the standard `Try` protocol and is residual, the
/// current function returns immediately. Otherwise the expression evaluates
/// to the protocol's output type.
pub struct TryOperator {
    inner: Option<Box<dyn Expression>>,
    pub attributes: Vec<Attribute>,
}



impl TryOperator {
    pub fn new(inner: Option<Box<dyn Expression>>) -> Self {
        TryOperator {
            inner,
            attributes: Vec::new(),
        }
    }

    pub fn get_inner(&self) -> Option<&dyn Expression> {
        self.inner.as_deref().map(|e| e.as_expression())
    }
}



impl AstNode for TryOperator {
    fn accept(&self, visitor: &mut dyn AstVisitor) {
        visitor.visit_try_operator(self);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}



impl Expression for TryOperator {
    fn as_expression(&self) -> &dyn Expression {
        self
    }
}

impl_attributable!(TryOperator);
