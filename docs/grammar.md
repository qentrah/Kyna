# Grammar (implemented subset)

Notation: `*` zero or more, `?` optional.

```ebnf
program       ::= (import | import-list | import-default | import-namespace)* declaration* EOF ;
import        ::= "import" STRING "as" IDENT ";" ;
import-list   ::= "import" "{" import-specifier ("," import-specifier)* "}" "from" STRING ";" ;
import-specifier ::= IDENT ("as" IDENT)? ;
import-default   ::= "import" IDENT "from" STRING ";" ;
import-namespace ::= "import" "*" "as" IDENT "from" STRING ";" ;
declaration   ::= "export"? ( variable | function | class | interface | enum | alias )
                | ("abstract" | "final") class | name-assignment | statement ;
name-assignment ::= IDENT (":" type)? "=" expression ";" ;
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
                | modifiers* IDENT (":" type ("=" expression)? | "=" expression) ";" ;
interface     ::= "intf" IDENT ("<" type-param ("," type-param)* ">")?
                  ("extends" type-arg ("," type-arg)*)? "{" interface-member* "}" ;
interface-member ::= "fn" IDENT "(" parameters? ")" ":" type ";"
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
void-arrow    ::= "(" ")" "=>" block ;
match-expr    ::= "match" "(" expression ")" "{" match-arm+ "}" ;
match-arm     ::= ("_" | expression) "=>" expression ";" ;
await-expr    ::= "await" unary ;
```

Use `export class` to make a class available to other modules. A declaration
such as `public class Item {}` is a syntax error. The visibility modifiers
`public`, `protected`, and `private` apply to class members. See
[Exporting classes](modules.md#exporting-classes).

A `name-assignment` is also valid inside a block. With an annotation it
declares a mutable binding in the current scope. Without one it assigns to
the nearest visible binding or introduces a mutable binding if the name is
new. A loop label can precede `loop`, `for`, or `while`.

In the `variable` production, both `var` and `const` may omit the
initializer only with the explicit annotation `: any`.
The compiler accepts `var value: any;` and rejects `var value: int;`.
An unannotated declaration such as `var value;` needs an initializer to
infer its type. See [Bindings and types](language-spec.md#bindings-and-types).

In a `match` arm, `0`, `1 + 1`, and `candidate()` are all expression
patterns. The checker requires a compatible subject and pattern type and
applies the [match exhaustiveness rules](language-spec.md#match-expressions).

The legacy spellings `let` (§ mutability), `set` (immutability), and `func`
(function) are accepted as aliases of `var`, `const`, and `fn`. See
`examples/language/syntax_overview.kyna` for a tour of the current syntax.

Precedence from low to high is assignment, `||`, `&&`, equality, comparison, `+/-`, `*/%`, unary, call/member.

Source files may use the `.kyna`/`.ky` extension for programs and `.kyna.d`/`.d.ky`/`.ky.d` for ambient type-definition files.
