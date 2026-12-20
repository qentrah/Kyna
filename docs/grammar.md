# Grammar (implemented subset)

Notation: `*` zero or more, `?` optional.

```ebnf
program       ::= (include | import | import-list | import-default | import-namespace)* declaration* EOF ;
include       ::= "include" (IDENT | STRING) ("as" IDENT)? ";" ;
import        ::= "import" STRING "as" IDENT ";" ;
import-list   ::= "import" "{" import-specifier ("," import-specifier)* "}" "from" STRING ";" ;
import-specifier ::= IDENT ("as" IDENT)? ;
import-default   ::= "import" IDENT "from" STRING ";" ;
import-namespace ::= "import" "*" "as" IDENT "from" STRING ";" ;
declaration   ::= "export"? modifiers* ( variable | function | class | interface ) | enum | alias | statement ;
export-list   ::= "export" "{" IDENT ("," IDENT)* "}" ";" ;
export-default-var ::= "export" "default" (variable | function | class | interface) ;
variable      ::= ("var" | "const") IDENT (":" type)? ("=" expression)? ";" ;
function      ::= ("fn" | "func") IDENT "(" parameters? ")" (":" type)? block
                | ("fn" | "func") IDENT generics "(" parameters? ")" ":" type block
                | "async" ("fn" | "func") IDENT "(" parameters? ")" ":" type block ;
alias         ::= "type" IDENT generics? "=" type ";" ;
generics      ::= "<" generic ("," generic)* ">" ;
generic       ::= IDENT (":" type)? ;
enum          ::= "enum" IDENT "{" variant ("," variant)* ","? "}" ;
variant       ::= IDENT ("(" (type ("," type)*)? ")")? ;
arrow-expr    ::= "(" parameters? ")" (":" type)? "=>" block ;
parameters    ::= IDENT ":" type ("," IDENT ":" type)* ;
class         ::= "class" IDENT generics? ("extends" IDENT)? ("implements" type-arg ("," type-arg)*)? "{" class-member* "}" ;
class-member  ::= modifiers* ("init" | ("fn" | "func") IDENT) "(" parameters? ")" (":" type)? (block | ";")
                | modifiers* IDENT ":" type ("=" expression)? ";" ;
interface     ::= "intf" IDENT ("<" type-param ("," type-param)* ">")?
                  ("extends" type-arg ("," type-arg)*)? "{" interface-member* "}" ;
interface-member ::= ("fn" | "func") IDENT "(" parameters? ")" ":" type ";"
                   | IDENT ":" type ";" | IDENT "?" ":" type ";"
                   | "[" IDENT ":" type "]" ":" type ";"        (* index signature *)
                   | "(" parameters? ")" ":" type ";"          (* call signature *)
                   | IDENT "(" parameters? ")" ":" type ";" ;  (* method *)
type-param    ::= IDENT ;
type          ::= IDENT ("<" type ("," type)* ">")? ("?")? ("|" type)* ;
loop-statement ::= (IDENT ":")? ( "while" "(" expression ")" block | "loop" block
                 | ("for" | "loop") "(" loop-init? ";" expression? ";" loop-clause? ")" block ) ;
loop-init     ::= ("var" | "const" | "let" | "set") IDENT (":" type)? "=" expression | loop-clause ;
loop-clause   ::= IDENT "=" expression | expression ;
switch        ::= "switch" "(" expression ")" "{" ( "case" expression ":" block | "default" ":" block )+ "}" ;
await-expr    ::= "await" unary ;
```

For standard namespaces use the bare name, as in `include os;`. See [module resolution](modules.md) for local aliases and installed packages.

The legacy spellings `let` (§ mutability), `set` (immutability), and `func`
(function) are accepted as aliases of `var`, `const`, and `fn`. See
`examples/language/syntax_overview.kyna` for a tour of the current syntax.

Precedence from low to high is assignment, `||`, `&&`, equality, comparison, `+/-`, `*/%`, unary, call/member.

Source files may use the `.kyna`/`.ky` extension for programs and `.kyna.d`/`.d.ky`/`.ky.d` for ambient type-definition files.
