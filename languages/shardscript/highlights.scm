; Tree-sitter highlighting for ShardScript.
;
; Precedence: when several patterns match the same node, the pattern that
; appears LATER in this file wins. Keep the broad `(identifier) @variable`
; fallback first and put the most specific patterns (calls, declarations)
; last, otherwise the fallback would paint over every capture.
;
; This file is also synced into editor extensions (e.g. shardscript-zed-extension).

; Broadest fallback: any bare identifier is a variable unless something below
; claims it as a type, property, namespace, function or keyword.
(identifier) @variable

; Literals and built-in values
(comment) @comment
(shebang) @comment
(string_literal) @string
(char_literal) @string.special
(number_literal) @number
(boolean_literal) @boolean
(null_literal) @constant.builtin
(this_expression) @variable.builtin

; Built-in types
(primitive_type) @type.builtin
(self_type) @type.builtin

; Keywords
[
  "using"
  "namespace"
  "struct"
  "interface"
  "enum"
  "func"
  "operator"
  "delegate"
  "where"
  "new"
  "drop"
  "return"
  "if"
  "unless"
  "then"
  "else"
  "while"
  "until"
  "for"
  "in"
  "break"
  "continue"
  "throw"
  "try"
  "catch"
  "defer"
  "await"
  "default"
  "var"
  "flags"
  "public"
  "private"
  "protected"
  "internal"
  "static"
  "async"
  "weak"
  "get"
  "set"
] @keyword

; Member access: `value.Member`. Overridden below when the member is the
; callee of a call expression.
(member_expression
  property: (identifier) @property)

; Type references. Applies to every place a type is written, including
; variable declarations (`name: Type`), base lists / interface implementation
; (`struct X : IFoo<T>`), parameters, fields, return types and casts.
(type (identifier) @type)

; Generic type references: the base name of `Box<int>` / `ns.Box<int>`.
(generic_type (identifier) @type)

; Qualified type references: every segment of `Foo.Bar.Baz`, including the
; nested scopes. Namespace positions are re-captured below.
(qualified_identifier (identifier) @type)

; Namespaces and using directives
(using_directive
  path: (identifier) @namespace)

(using_directive
  (qualified_identifier (identifier) @namespace))

(namespace_declaration
  name: (identifier) @namespace)

(namespace_declaration
  (qualified_identifier (identifier) @namespace))

; Namespace qualifiers in expressions: `my::nested::Echo()`
(member_expression
  object: (primary_expression (identifier) @namespace)
  "::")

(member_expression
  object: (member_expression property: (identifier) @namespace)
  "::")

; Declarations
(struct_declaration
  name: (identifier) @type)

(interface_declaration
  name: (identifier) @type)

(enum_declaration
  name: (identifier) @type)

(delegate_declaration
  name: (identifier) @type)

(enum_member
  name: (identifier) @constant)

(function_declaration
  name: (identifier) @function)

(constructor_declaration
  "new" @constructor)

(operator_declaration
  operator: (overloadable_operator) @operator)

(property_declaration
  name: (identifier) @property)

(indexer_declaration
  name: (identifier) @property)

(field_declaration
  name: (identifier) @property)

(parameter
  name: (identifier) @variable.parameter)

(type_parameter
  name: (identifier) @variable.parameter)

(variable_declaration
  name: (identifier) @variable)

(for_statement
  variable: (identifier) @variable)

(attribute
  name: (identifier) @attribute)

; Function invocations. Most specific, so they win over the `@property` and
; `@variable` captures above.
(call_expression
  function: (primary_expression (identifier) @function.call))

(call_expression
  function: (member_expression
    property: (identifier) @function.call))

(generic_call_expression
  function: (identifier) @function.call)

(generic_call_expression
  function: (member_expression
    property: (identifier) @function.call))

; Operators
[
  "="
  ":="
  "+="
  "-="
  "*="
  "/="
  "%="
  "^="
  "++"
  "--"
  "+"
  "-"
  "*"
  "/"
  "%"
  "&"
  "|"
  "^"
  "!"
  "not"
  "and"
  "or"
  "=="
  "!="
  "<"
  "<="
  ">"
  ">="
  "is"
  "as"
  "<<"
  ">>"
  "??"
  "->"
  "=>"
  ".."
  "..&"
  "?"
] @operator

; Brackets and delimiters
[
  "("
  ")"
  "["
  "]"
  "{"
  "}"
] @punctuation.bracket

[
  ","
  ";"
  "."
  "::"
  ":"
] @punctuation.delimiter
