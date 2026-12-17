//! File-to-AST parser for the `.mc` language. The grammar lives in `grammar.pest`;
//! this file turns pest's parse tree into our AST.

#![allow(dead_code)]

use anyhow::{Result, bail};
use pest::{
    Parser,
    error::{Error as PestError, ErrorVariant, InputLocation, LineColLocation},
    iterators::Pair,
    pratt_parser::{Assoc, Op, PrattParser},
};
use pest_derive::Parser;
use std::sync::LazyLock;

#[derive(Parser)]
#[grammar = "language/grammar.pest"]
struct McParser;

// ── AST ──

#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Import {
        path: String,
        alias: Option<String>,
    },
    Material {
        name: String,
        fields: Vec<(String, Expr)>,
    },
    /// `function name(params) type { ... }`: returns a value
    Function(FunctionDef),
    /// `shape` / `scene` / `object` / `transformer`: they share the same syntax
    Def(Def),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FunctionDef {
    pub name: String,
    pub params: Vec<Param>,
    pub return_type: String,
    pub body: Body,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefKind {
    Shape,
    Scene,
    Object,
    Transformer,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Def {
    pub kind: DefKind,
    pub name: String,
    pub params: Vec<Param>,
    pub body: DefBody,
    /// Written with `simple` instead of `glsl`, only for a raw glsl body
    pub simple: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DefBody {
    Body(Body),
    /// Raw GLSL, kept verbatim (without the outer braces)
    Glsl(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub ty: String,
    pub name: String,
    pub default: Option<Expr>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    pub variables: Vec<(String, Expr)>,
    pub outputs: Vec<Expr>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Int(i32),
    Float(f32),
    Path(Vec<String>),
    Tuple(Vec<Expr>),
    /// `a::b(args)`
    Call {
        path: Vec<String>,
        args: Vec<Arg>,
    },
    /// `receiver.a::b(args)`
    ModifierCall {
        receiver: Box<Expr>,
        path: Vec<String>,
        args: Vec<Arg>,
    },
    /// `base.xyz`: picks (and reorders) components of a vector
    Swizzle {
        base: Box<Expr>,
        components: String,
    },
    Binary {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
}

/// A call argument: positional (`expr`) or named (`name: expr`)
#[derive(Debug, Clone, PartialEq)]
pub struct Arg {
    pub name: Option<String>,
    pub value: Expr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
}

// ── Parse tree -> AST ──

/// Parses the source of a `.mc` file into its AST. Errors are formatted with `<input>` as the file name.
pub fn parse(src: &str) -> Result<File> {
    parse_named("<input>", src)
}

/// Like [`parse`], but `name` (usually the file path) is shown in error messages
pub fn parse_named(name: &str, src: &str) -> Result<File> {
    let file = McParser::parse(Rule::file, src)
        .map_err(|e| anyhow::Error::msg(format_error(name, src, e)))?
        .next()
        .unwrap();
    let items = file
        .into_inner()
        .filter(|p| p.as_rule() != Rule::EOI)
        .map(build_item)
        .collect::<Result<_>>()?;
    Ok(File { items })
}

/// Renders a pest error in the style of rustc diagnostics:
///
/// ```text
/// error: expected `expr`, found `}`
///  --> file.mc:3:9
///   |
/// 3 | let a = }
///   |         ^ unexpected `}`
/// ```
fn format_error(name: &str, src: &str, e: PestError<Rule>) -> String {
    let (line, col) = match e.line_col {
        LineColLocation::Pos(p) | LineColLocation::Span(p, _) => p,
    };
    let start = match e.location {
        InputLocation::Pos(p) | InputLocation::Span((p, _)) => p,
    };

    let rest = &src[start..];
    let found = match rest.chars().next() {
        None => "end of input".to_string(),
        Some('\n') => "newline".to_string(),
        Some(c) => {
            let word: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            format!("`{}`", if word.is_empty() { c.to_string() } else { word })
        }
    };

    let message = match &e.variant {
        ErrorVariant::ParsingError { positives, .. } if !positives.is_empty() => {
            let mut names: Vec<String> = positives.iter().map(|r| format!("`{r:?}`")).collect();
            names.dedup();
            let list = match names.split_last() {
                Some((last, rest)) if !rest.is_empty() => {
                    format!("{} or {last}", rest.join(", "))
                }
                _ => names.join(""),
            };
            format!("expected {list}, found {found}")
        }
        ErrorVariant::ParsingError { .. } => format!("unexpected {found}"),
        ErrorVariant::CustomError { message } => message.clone(),
    };

    // Underline the whole span when it stays on one line, else just the first token
    let width = match e.line_col {
        LineColLocation::Span((_, c1), (l2, c2)) if l2 == line && c2 > c1 => c2 - c1,
        _ if found.starts_with('`') => found.trim_matches('`').chars().count(),
        _ => 1,
    };

    let gutter = " ".repeat(line.to_string().len());
    let text = e.line().replace('\t', " ");
    format!(
        "error: {message}\n{gutter}--> {name}:{line}:{col}\n{gutter} |\n{line} | {text}\n{gutter} | {pad}{carets} {label}",
        pad = " ".repeat(col - 1),
        carets = "^".repeat(width),
        label = format!("unexpected {found}"),
    )
}

/// Builds a top-level item of the file: an import, a material, a function or a definition.
fn build_item(pair: Pair<Rule>) -> Result<Item> {
    match pair.as_rule() {
        Rule::import => {
            let mut inner = pair.into_inner();
            let path = inner.next().unwrap().as_str().trim_matches('"').to_string();
            let alias = inner.next().map(|p| p.as_str().to_string());
            Ok(Item::Import { path, alias })
        }
        Rule::material => {
            let mut inner = pair.into_inner();
            let name = inner.next().unwrap().as_str().to_string();
            let fields = inner
                .map(|field| {
                    let mut f = field.into_inner();
                    let name = f.next().unwrap().as_str().to_string();
                    Ok((name, build_expr(f.next().unwrap())?))
                })
                .collect::<Result<_>>()?;
            Ok(Item::Material { name, fields })
        }
        Rule::function => Ok(Item::Function(build_function(pair)?)),
        Rule::shape | Rule::scene | Rule::object | Rule::transformer => {
            Ok(Item::Def(build_def(pair)?))
        }
        rule => bail!("no AST builder for rule {rule:?}"),
    }
}

/// Builds a `shape`, `scene`, `object` or `transformer`: the keyword gives the kind, then the name,
/// the parameters and a body that is either expressions or raw glsl.
fn build_def(pair: Pair<Rule>) -> Result<Def> {
    let kind = match pair.as_rule() {
        Rule::shape => DefKind::Shape,
        Rule::scene => DefKind::Scene,
        Rule::object => DefKind::Object,
        Rule::transformer => DefKind::Transformer,
        rule => bail!("{rule:?} is not a definition"),
    };
    let mut inner = pair.into_inner();
    let name = inner.next().unwrap().as_str().to_string();
    let mut params = Vec::new();
    let mut body = None;
    let mut simple = false;
    for p in inner {
        match p.as_rule() {
            Rule::param => params.push(build_param(p)?),
            // body -> function_body | glsl_function_body
            Rule::body => {
                let b = p.into_inner().next().unwrap();
                body = Some(match b.as_rule() {
                    // glsl_function_body -> glsl_keyword glsl_raw
                    Rule::glsl_function_body => {
                        let mut parts = b.into_inner();
                        simple = parts.next().unwrap().as_str() == "simple";
                        DefBody::Glsl(parts.next().unwrap().as_str().to_string())
                    }
                    Rule::function_body => DefBody::Body(build_body(b)?),
                    rule => bail!("no AST builder for rule {rule:?}"),
                });
            }
            rule => bail!("unexpected rule {rule:?} in {kind:?}"),
        }
    }
    Ok(Def {
        kind,
        name,
        params,
        body: body.unwrap(),
        simple,
    })
}

/// Builds a `function`: its name, parameters, return type and body.
fn build_function(pair: Pair<Rule>) -> Result<FunctionDef> {
    let mut inner = pair.into_inner();
    let name = inner.next().unwrap().as_str().to_string();
    let mut params = Vec::new();
    let mut return_type = None;
    let mut body = None;
    for p in inner {
        match p.as_rule() {
            Rule::param => params.push(build_param(p)?),
            Rule::r#type => return_type = Some(p.as_str().to_string()),
            Rule::function_body => body = Some(build_body(p)?),
            rule => bail!("unexpected rule {rule:?} in function"),
        }
    }
    Ok(FunctionDef {
        name,
        params,
        return_type: return_type.unwrap(),
        body: body.unwrap(),
    })
}

/// Builds a body: the variable definitions in order, and the expressions that are its outputs.
fn build_body(pair: Pair<Rule>) -> Result<Body> {
    let mut variables = Vec::new();
    let mut outputs = Vec::new();
    for p in pair.into_inner() {
        match p.as_rule() {
            Rule::variable_def => {
                let mut v = p.into_inner();
                let name = v.next().unwrap().as_str().to_string();
                variables.push((name, build_expr(v.next().unwrap())?));
            }
            Rule::expr => outputs.push(build_expr(p)?),
            rule => bail!("unexpected rule {rule:?} in function body"),
        }
    }
    Ok(Body { variables, outputs })
}

/// function_call -> (path, args)
fn build_call(pair: Pair<Rule>) -> Result<(Vec<String>, Vec<Arg>)> {
    let mut inner = pair.into_inner();
    let path = build_path(inner.next().unwrap());
    let args = inner
        .map(|arg| {
            // argument -> field | expr
            let a = arg.into_inner().next().unwrap();
            Ok(if a.as_rule() == Rule::field {
                let mut f = a.into_inner();
                let name = f.next().unwrap().as_str().to_string();
                Arg {
                    name: Some(name),
                    value: build_expr(f.next().unwrap())?,
                }
            } else {
                Arg {
                    name: None,
                    value: build_expr(a)?,
                }
            })
        })
        .collect::<Result<_>>()?;
    Ok((path, args))
}

/// Builds a `a::b::c` path as its list of names.
fn build_path(pair: Pair<Rule>) -> Vec<String> {
    pair.into_inner().map(|p| p.as_str().to_string()).collect()
}

/// Builds a parameter: its type, name and optional default value.
fn build_param(pair: Pair<Rule>) -> Result<Param> {
    let mut inner = pair.into_inner();
    let ty = inner.next().unwrap().as_str().to_string();
    let name = inner.next().unwrap().as_str().to_string();
    let default = inner.next().map(build_expr).transpose()?;
    Ok(Param { ty, name, default })
}

// Lowest precedence first; operators on the same `.op()` line share a level.
static PRATT: LazyLock<PrattParser<Rule>> = LazyLock::new(|| {
    PrattParser::new()
        .op(Op::infix(Rule::add, Assoc::Left) | Op::infix(Rule::sub, Assoc::Left))
        .op(Op::infix(Rule::mul, Assoc::Left) | Op::infix(Rule::div, Assoc::Left))
});

/// Components come from one of the sets `xyzw`, `rgba` or `stpq`, never mixed
fn check_swizzle(components: &str) -> Result<()> {
    let ok = ["xyzw", "rgba", "stpq"]
        .iter()
        .any(|set| components.chars().all(|c| set.contains(c)));
    if !ok {
        bail!(
            "`.{components}` is not a swizzle: use letters of only one of `xyzw`, `rgba` or `stpq`"
        );
    }
    Ok(())
}

/// Builds an expression. Operators go through the Pratt parser (`*` and `/` bind tighter than `+` and `-`),
/// and a chain like `a.rotate(x).xyz` becomes nested `ModifierCall` and `Swizzle` nodes, the first one innermost.
fn build_expr(pair: Pair<Rule>) -> Result<Expr> {
    if pair.as_rule() == Rule::expr {
        return PRATT
            .map_primary(build_expr)
            .map_infix(|lhs, op, rhs| {
                let op = match op.as_rule() {
                    Rule::add => BinOp::Add,
                    Rule::sub => BinOp::Sub,
                    Rule::mul => BinOp::Mul,
                    Rule::div => BinOp::Div,
                    rule => bail!("unexpected operator {rule:?}"),
                };
                Ok(Expr::Binary {
                    op,
                    lhs: Box::new(lhs?),
                    rhs: Box::new(rhs?),
                })
            })
            .parse(pair.into_inner());
    }
    Ok(match pair.as_rule() {
        Rule::int => Expr::Int(pair.as_str().parse()?),
        Rule::float => Expr::Float(pair.as_str().parse()?),
        Rule::path => Expr::Path(build_path(pair)),
        Rule::function_call => {
            let (path, args) = build_call(pair)?;
            Expr::Call { path, args }
        }
        // (function_call | path) ~ ("." ~ function_call)*
        Rule::modified_function_call => {
            let mut inner = pair.into_inner();
            let mut expr = build_expr(inner.next().unwrap())?;
            for call in inner {
                if call.as_rule() == Rule::swizzle {
                    let components = call.as_str().to_string();
                    check_swizzle(&components)?;
                    expr = Expr::Swizzle {
                        base: Box::new(expr),
                        components,
                    };
                    continue;
                }
                let (path, args) = build_call(call)?;
                expr = Expr::ModifierCall {
                    receiver: Box::new(expr),
                    path,
                    args,
                };
            }
            expr
        }
        Rule::tuple => Expr::Tuple(pair.into_inner().map(build_expr).collect::<Result<_>>()?),
        rule => bail!("no AST builder for rule {rule:?}"),
    })
}

// AI used to generate these tests
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_import_and_material() {
        let file = parse(
            r#"import "./materials.mc" as mat // comment
               material Gold { albedo: (1.0, 0.5, 0), metallic: 1, }"#,
        )
        .unwrap();
        assert_eq!(
            file.items[0],
            Item::Import {
                path: "./materials.mc".into(),
                alias: Some("mat".into())
            }
        );
        let Item::Material { name, fields } = &file.items[1] else {
            panic!()
        };
        assert_eq!(name, "Gold");
        assert_eq!(
            fields[0].1,
            Expr::Tuple(vec![Expr::Float(1.0), Expr::Float(0.5), Expr::Int(0)])
        );
    }

    #[test]
    fn parses_materials_example() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/examples/materials.mc"
        ))
        .unwrap();
        assert_eq!(parse(&src).unwrap().items.len(), 16);
    }

    #[test]
    fn parses_all_examples() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/examples");
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let src = std::fs::read_to_string(&path).unwrap();
            if let Err(e) = parse(&src) {
                panic!("{}: {e}", path.display());
            }
        }
    }

    #[test]
    fn parses_the_simple_keyword_like_glsl() {
        let src = "shape A(ray p) simple { return length(p) - 1.0; }\nshape B(ray p) glsl { return 1.0; }\nshape C(ray p) simplex {}";
        assert!(parse(src).is_err(), "simplex is not a keyword");
        let file = parse(&src[..src.find("shape C").unwrap()]).unwrap();
        let simple: Vec<bool> = file
            .items
            .iter()
            .map(|item| match item {
                Item::Def(def) => {
                    assert!(matches!(&def.body, DefBody::Glsl(code) if code.contains("return")));
                    def.simple
                }
                _ => panic!(),
            })
            .collect();
        assert_eq!(simple, [true, false]);
    }

    #[test]
    fn parses_glsl_shape() {
        let src = "shape Link(ray p, float le, float r1 = 0.1) glsl {\n  if (x) { y(); } // c\n  return 1.0;\n}\nmaterial M {}";
        let file = parse(src).unwrap();
        let Item::Def(Def {
            kind,
            name,
            params,
            body: DefBody::Glsl(glsl),
            simple,
        }) = &file.items[0]
        else {
            panic!()
        };
        assert_eq!(*kind, DefKind::Shape);
        assert!(!simple);
        assert_eq!(name, "Link");
        assert_eq!(params.len(), 3);
        assert_eq!(params[2].default, Some(Expr::Float(0.1)));
        assert_eq!(glsl.trim(), "if (x) { y(); } // c\n  return 1.0;");
        assert_eq!(file.items.len(), 2);
    }

    #[test]
    fn parses_function_body_and_calls() {
        let src = "shape S(ray p, float r = 1.0) { let a = sphere(r: 1.0, 2).move(1, 2, 3) output: a + m::x }";
        let file = parse(src).unwrap();
        let Item::Def(Def {
            name,
            params,
            body: DefBody::Body(body),
            ..
        }) = &file.items[0]
        else {
            panic!()
        };
        assert_eq!(name, "S");
        assert_eq!(params.len(), 2);
        assert_eq!(body.variables.len(), 1);
        assert_eq!(body.outputs.len(), 1);
        let Expr::ModifierCall {
            receiver,
            path,
            args,
        } = &body.variables[0].1
        else {
            panic!()
        };
        assert_eq!(path, &["move"]);
        assert_eq!(args.len(), 3);
        let Expr::Call { path, args } = &**receiver else {
            panic!()
        };
        assert_eq!(path, &["sphere"]);
        assert_eq!(args[0].name.as_deref(), Some("r"));
        assert_eq!(args[1].name, None);
    }

    #[test]
    fn parses_scene_object_transformer() {
        let src = "scene Main { output: a() }\nobject O(vec3 p) glsl { return 1.0; }\ntransformer T(ray p) { output: p }";
        let file = parse(src).unwrap();
        let kinds: Vec<_> = file
            .items
            .iter()
            .map(|i| match i {
                Item::Def(d) => d.kind,
                _ => panic!(),
            })
            .collect();
        assert_eq!(
            kinds,
            [DefKind::Scene, DefKind::Object, DefKind::Transformer]
        );
    }

    #[test]
    fn operator_precedence() {
        let file = parse("material M { a: 1 + 2 * 3 - 4, b: (1, -0.5) }").unwrap();
        let Item::Material { fields, .. } = &file.items[0] else {
            panic!()
        };
        let int = |n| Box::new(Expr::Int(n));
        let bin = |op, lhs, rhs| Box::new(Expr::Binary { op, lhs, rhs });
        // (1 + (2 * 3)) - 4
        let expected = bin(
            BinOp::Sub,
            bin(BinOp::Add, int(1), bin(BinOp::Mul, int(2), int(3))),
            int(4),
        );
        assert_eq!(fields[0].1, *expected);
        assert_eq!(
            fields[1].1,
            Expr::Tuple(vec![Expr::Int(1), Expr::Float(-0.5)])
        );
    }

    #[test]
    fn parentheses_and_operand_order() {
        let field = |src: &str| {
            let file = parse(&format!("material M {{ a: {src} }}")).unwrap();
            let Item::Material { mut fields, .. } = file.items.into_iter().next().unwrap() else {
                panic!()
            };
            fields.remove(0).1
        };
        let int = |n| Box::new(Expr::Int(n));
        let bin = |op, lhs, rhs| Expr::Binary { op, lhs, rhs };
        let vec3 = Expr::Tuple(vec![Expr::Int(1), Expr::Int(2), Expr::Int(3)]);

        // parentheses override precedence: (1 + 2) * 3
        assert_eq!(
            field("(1 + 2) * 3"),
            bin(
                BinOp::Mul,
                Box::new(bin(BinOp::Add, int(1), int(2))),
                int(3)
            )
        );
        // ... and can be nested / redundant
        assert_eq!(field("((4))"), Expr::Int(4));
        // a tuple still parses as a tuple, and works on either side of an operator
        assert_eq!(
            field("2 * (1, 2, 3)"),
            bin(BinOp::Mul, int(2), Box::new(vec3.clone()))
        );
        assert_eq!(
            field("(1, 2, 3) * 2"),
            bin(BinOp::Mul, Box::new(vec3.clone()), int(2))
        );
        assert_eq!(field("1 - 2"), bin(BinOp::Sub, int(1), int(2)));
        assert_eq!(field("1-2"), bin(BinOp::Sub, int(1), int(2)));
    }
}
