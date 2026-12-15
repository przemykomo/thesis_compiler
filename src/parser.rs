use std::{collections::HashMap, iter::Peekable, ops::Range, slice::Iter};

use crate::{ast::*, diagnostics::Diagnostic, lexer::Token};

type TokenIter<'t, 'a> = &'t mut Peekable<Iter<'a, (Token, Range<usize>)>>;
const ITEMS_FIRST: [Token; 5] = [
    Token::Fn,
    Token::Struct,
    Token::Union,
    Token::Let,
    Token::Extern,
];
const FN_BODY_FIRST: [Token; 2] = [Token::Semicolon, Token::LBrace];

pub fn parse_tokens<'a>(tokens: Vec<(Token, Range<usize>)>, source: &'a str) -> ParsedFile<'a> {
    let mut ast = ParsedFile {
        functions: HashMap::new(),
        structs: HashMap::new(),
        unions: HashMap::new(),
        globals: HashMap::new(),
        diagnostics: Vec::new(),
    };

    let mut tokens = tokens.iter().peekable();
    while tokens.peek().is_some() {
        if parse_item(&mut ast, &mut tokens, source).is_none() {
            if tokens.peek().is_none() {
                ast.diagnostics.push(Diagnostic::EOF);
            }
            skip_to(&mut tokens, &ITEMS_FIRST);
        }
    }

    ast
}

fn parse_item<'a>(ast: &mut ParsedFile<'a>, tokens: TokenIter, source: &'a str) -> Option<()> {
    let token = tokens.next().unwrap();
    match token.0 {
        Token::Fn => parse_fn(ast, tokens, source)?,
        Token::Struct => parse_struct_union(ast, tokens, source, false)?,
        Token::Union => parse_struct_union(ast, tokens, source, true)?,
        Token::Extern => parse_global_var(ast, tokens, source, true)?,
        Token::Let => parse_global_var(ast, tokens, source, false)?,
        // TODO error productions for C-style functions here
        _ => {
            ast.diagnostics.push(Diagnostic::UnexpectedToken {
                unexpected: token.0,
                range: token.1.clone(),
                expected: &ITEMS_FIRST,
            });
            return None;
        }
    }
    Some(())
}

// Simple panic mode error recovery
fn skip_to(
    tokens: &mut Peekable<Iter<'_, (Token, Range<usize>)>>,
    expected: &[Token],
) -> Option<()> {
    //TODO possibly match parenthesis
    //maybe instead of treating parenthesis as a normal token, it could be a separate argument with
    //a nesting integer added so that I can skip more nested parentheses
    //actually I don't need a param, I can just start with a counter = 0 and just stop when it
    //becomes negative, even if a closing parenthesis wasn't in the expected tokens
    //but then my expectation that it's either ; or } wouldn't hold in parse_scope
    while !expected.contains(&tokens.peek()?.0) {
        tokens.next();
    }
    Some(())
}

fn expect(
    expected: Token,
    ast: &mut ParsedFile<'_>,
    tokens: TokenIter,
) -> Option<(Token, Range<usize>)> {
    let token = tokens.next()?;
    if token.0 == expected {
        return Some(token.clone());
    }

    ast.diagnostics.push(Diagnostic::UnexpectedToken2 {
        unexpected: token.0,
        range: token.1.clone(),
        expected: expected,
    });
    None
}

fn check_for_duplicate_def<'a>(ast: &mut ParsedFile<'a>, source: &'a str, ident: Range<usize>) {
    let k = &source[ident.clone()];
    if let Some(old) = ast.functions.get(k) {
        ast.diagnostics.push(Diagnostic::DuplicateDefinition {
            range: ident,
            old: old.ident.clone(),
        });
    } else if let Some(old) = ast.structs.get(k) {
        ast.diagnostics.push(Diagnostic::DuplicateDefinition {
            range: ident,
            old: old.ident.clone(),
        });
    } else if let Some(old) = ast.unions.get(k) {
        ast.diagnostics.push(Diagnostic::DuplicateDefinition {
            range: ident,
            old: old.ident.clone(),
        });
    } else if let Some(old) = ast.globals.get(k) {
        ast.diagnostics.push(Diagnostic::DuplicateDefinition {
            range: ident,
            old: old.ident.clone(),
        });
    }
}

fn parse_global_var<'a>(
    ast: &mut ParsedFile<'a>,
    tokens: TokenIter,
    source: &'a str,
    ext: bool,
) -> Option<()> {
    let ident = expect(Token::Ident, ast, tokens)?;
    expect(Token::Colon, ast, tokens)?;
    let ty = parse_type(ast, tokens, source)?;
    expect(Token::Semicolon, ast, tokens)?;

    let k = &source[ident.1.clone()];
    check_for_duplicate_def(ast, source, ident.1.clone());
    ast.globals.insert(
        k,
        Global {
            ident: ident.1.clone(),
            ty: ty.0,
            ext,
        },
    );

    Some(())
}

fn parse_struct_union<'a>(
    ast: &mut ParsedFile<'a>,
    tokens: TokenIter,
    source: &'a str,
    union: bool,
) -> Option<()> {
    let ident = expect(Token::Ident, ast, tokens)?;
    expect(Token::LBrace, ast, tokens)?;
    let fields = parse_field_decl_list(ast, tokens, source)?;
    if fields.is_empty() {
        if union {
            ast.diagnostics.push(Diagnostic::EmptyUnion {
                range: ident.1.clone(),
            });
        } else {
            ast.diagnostics.push(Diagnostic::EmptyStruct {
                range: ident.1.clone(),
            });
        }
    }

    check_for_duplicate_def(ast, source, ident.1.clone());
    let map = if union {
        &mut ast.unions
    } else {
        &mut ast.structs
    };

    map.insert(
        &source[ident.1.clone()],
        StructDecl {
            ident: ident.1.clone(),
            fields,
        },
    );
    Some(())
}

fn parse_fn_args(
    ast: &mut ParsedFile<'_>,
    tokens: TokenIter,
    source: &str,
) -> Option<(Vec<FieldDecl>, bool)> {
    let mut fields = Vec::new();
    while tokens.peek()?.0 != Token::RParen {
        if tokens.peek()?.0 == Token::Ellipsis {
            let (_, range) = tokens.next().unwrap();
            if tokens.peek()?.0 != Token::RParen {
                ast.diagnostics.push(Diagnostic::EllipsisNotLast {
                    range: range.clone(),
                });
                skip_to(tokens, &[Token::Comma, Token::RParen])?;
            } else {
                tokens.next();
                return Some((fields, true));
            }
        } else if let Some(field) = parse_field_decl(ast, tokens, source) {
            fields.push(field);
        } else {
            skip_to(tokens, &[Token::Comma, Token::RParen])?;
        }

        if tokens.peek()?.0 == Token::RParen {
            break;
        }

        expect(Token::Comma, ast, tokens);
    }
    tokens.next();

    Some((fields, false))
}

/// Parse comma separated `ident: type` declarations
fn parse_field_decl_list(
    ast: &mut ParsedFile<'_>,
    tokens: TokenIter,
    source: &str,
) -> Option<Vec<FieldDecl>> {
    let mut fields = Vec::new();
    while tokens.peek()?.0 != Token::RBrace {
        if let Some(field) = parse_field_decl(ast, tokens, source) {
            fields.push(field);
        } else {
            skip_to(tokens, &[Token::Comma, Token::RBrace])?;
        }

        if tokens.peek()?.0 == Token::RBrace {
            break;
        }

        expect(Token::Comma, ast, tokens);
    }
    tokens.next();

    Some(fields)
}

fn parse_field_decl(
    ast: &mut ParsedFile<'_>,
    tokens: TokenIter,
    source: &str,
) -> Option<FieldDecl> {
    let ident = expect(Token::Ident, ast, tokens)?;
    expect(Token::Colon, ast, tokens)?;
    let ty = parse_type(ast, tokens, source)?.0;

    Some(FieldDecl { ident: ident.1, ty })
}

fn parse_type(
    ast: &mut ParsedFile<'_>,
    tokens: TokenIter,
    source: &str,
) -> Option<(Type, Range<usize>)> {
    let token = tokens.next()?;
    let ty = match token.0 {
        Token::Ident => Type::Custom(token.1.clone()),
        Token::Void => Type::Void,
        Token::I8 => Type::I8,
        Token::U8 => Type::U8,
        Token::I16 => Type::I16,
        Token::U16 => Type::U16,
        Token::I32 => Type::I32,
        Token::U32 => Type::U32,
        Token::I64 => Type::I64,
        Token::U64 => Type::U64,
        Token::F32 => Type::F32,
        Token::F64 => Type::F64,
        Token::Bool => Type::Boolean,
        Token::Char => Type::Char,
        Token::Asterisk => {
            let ty = parse_type(ast, tokens, source)?;
            return Some((Type::Pointer(Box::new(ty.0)), token.1.start..ty.1.end));
        }
        Token::LBracket => {
            let ty = parse_type(ast, tokens, source)?;
            expect(Token::Semicolon, ast, tokens)?;
            let len_token = expect(Token::IntLit, ast, tokens)?;
            let Ok(len): &Result<usize, _> = &source[len_token.1.clone()].parse() else {
                ast.diagnostics.push(Diagnostic::InvalidArrayLen {
                    range: len_token.1.clone(),
                });
                return None;
            };

            let end = expect(Token::RBracket, ast, tokens)?;
            return Some((Type::Array(Box::new(ty.0), *len), token.1.start..end.1.end));
        }
        Token::Fn => {
            expect(Token::LParen, ast, tokens)?;

            let mut args = Vec::new();
            let mut variadic = false;
            while tokens.peek()?.0 != Token::RParen {
                if tokens.peek()?.0 == Token::Ellipsis {
                    let (_, range) = tokens.next().unwrap();
                    if tokens.peek()?.0 != Token::RParen {
                        ast.diagnostics.push(Diagnostic::EllipsisNotLast {
                            range: range.clone(),
                        });
                        skip_to(tokens, &[Token::Comma, Token::RParen])?;
                    } else {
                        variadic = true;
                        break;
                    }
                } else if let Some(arg) = parse_type(ast, tokens, source) {
                    args.push(FieldDecl {
                        ident: arg.1, // Just using the type as an ident for now
                        ty: arg.0,
                    });
                } else {
                    skip_to(tokens, &[Token::Comma, Token::RParen])?;
                }

                if tokens.peek()?.0 == Token::RParen {
                    break;
                }

                expect(Token::Comma, ast, tokens);
            }
            let mut end = tokens.next()?.1.end;

            let ret = parse_fn_return_type(ast, tokens, source)?;
            if let Some(range) = ret.1 {
                end = range.end;
            }

            return Some((
                Type::Fn {
                    args,
                    variadic,
                    return_ty: Box::new(ret.0),
                },
                token.1.start..end,
            ));
        }
        _ => {
            ast.diagnostics.push(Diagnostic::ExpectedType {
                unexpected: token.0,
                range: token.1.clone(),
            });
            return None;
        }
    };

    Some((ty, token.1.clone()))
}

fn parse_fn<'a>(ast: &mut ParsedFile<'a>, tokens: TokenIter, source: &'a str) -> Option<()> {
    let ident = expect(Token::Ident, ast, tokens)?;
    expect(Token::LParen, ast, tokens)?;
    let (args, variadic) = parse_fn_args(ast, tokens, source)?;
    let return_ty = match parse_fn_return_type(ast, tokens, source) {
        Some(r) => r.0,
        None => {
            skip_to(tokens, &FN_BODY_FIRST)?;
            Type::Void
        }
    };

    let token = tokens.peek()?;
    let body = match token.0 {
        Token::Semicolon => {
            tokens.next();
            None
        }
        Token::LBrace => {
            tokens.next();
            Some(parse_scope(ast, tokens, source)?)
        }
        _ => {
            ast.diagnostics.push(Diagnostic::UnexpectedToken {
                unexpected: token.0,
                range: token.1.clone(),
                expected: &FN_BODY_FIRST,
            });
            // Skip this function entirely
            skip_to(tokens, &ITEMS_FIRST)?;
            return Some(());
        }
    };

    if variadic && body.is_some() {
        ast.diagnostics.push(Diagnostic::VariadicFnDef {
            range: ident.1.clone(),
        });
    }

    check_for_duplicate_def(ast, source, ident.1.clone());
    ast.functions.insert(
        &source[ident.1.clone()],
        FnDecl {
            ident: ident.1.clone(),
            return_ty,
            args,
            variadic,
            body,
        },
    );

    Some(())
}

fn parse_fn_return_type(
    ast: &mut ParsedFile<'_>,
    tokens: TokenIter,
    source: &str,
) -> Option<(Type, Option<Range<usize>>)> {
    if tokens.peek()?.0 != Token::Arrow {
        return Some((Type::Void, None));
    }

    tokens.next();
    let a = parse_type(ast, tokens, source)?;
    Some((a.0, Some(a.1)))
}

fn parse_scope(
    ast: &mut ParsedFile<'_>,
    tokens: TokenIter,
    source: &str,
) -> Option<Vec<Statement>> {
    let mut statements: Vec<Statement> = Vec::new();
    while tokens.peek()?.0 != Token::RBrace {
        let mut skip_semi = false;
        if let Some((stmt, skip)) = parse_statement(ast, tokens, source) {
            statements.push(stmt);
            skip_semi = skip;
        } else {
            skip_to(tokens, &[Token::Semicolon, Token::RBrace])?;
        }

        if tokens.peek().unwrap().0 == Token::RBrace {
            break;
        }

        if !skip_semi {
            expect(Token::Semicolon, ast, tokens);
        }
    }
    tokens.next();

    Some(statements)
}

fn parse_statement(
    ast: &mut ParsedFile<'_>,
    tokens: TokenIter,
    source: &str,
) -> Option<(Statement, bool)> {
    let mut skip_semi = false;
    let token = tokens.peek()?;
    let stmt = match token.0 {
        Token::Let => {
            tokens.next();
            let ident = expect(Token::Ident, ast, tokens)?;
            let ty = if tokens.peek()?.0 == Token::Colon {
                tokens.next();
                Some(parse_type(ast, tokens, source)?.0)
            } else {
                None
            };

            let expr = if tokens.peek()?.0 == Token::Eq {
                tokens.next();
                Some(parse_expr(ast, tokens, false, source)?)
            } else {
                None
            };

            Statement::Let {
                ident: ident.1,
                expr,
                ty,
            }
        }
        Token::If => parse_if(ast, tokens, source, &mut skip_semi)?,
        Token::While => {
            tokens.next();
            let expr = parse_expr(ast, tokens, true, source)?;
            expect(Token::LBrace, ast, tokens)?;
            let body = parse_scope(ast, tokens, source)?;

            skip_semi = true;
            Statement::While { expr, body }
        }
        Token::Return => {
            let span = token.1.clone();
            tokens.next();
            let expr = if tokens.peek()?.0 == Token::Semicolon {
                None
            } else {
                Some(parse_expr(ast, tokens, false, source)?)
            };
            Statement::Return { span, expr }
        }
        Token::Break => {
            let span = token.1.clone();
            tokens.next();
            Statement::Break(span)
        }
        Token::Continue => {
            let span = token.1.clone();
            tokens.next();
            Statement::Continue(span)
        }
        _ => Statement::Expr(parse_expr(ast, tokens, false, source)?),
    };

    Some((stmt, skip_semi))
}

fn parse_if(
    ast: &mut ParsedFile<'_>,
    tokens: TokenIter,
    source: &str,
    skip_semi: &mut bool,
) -> Option<Statement> {
    tokens.next();
    let expr = parse_expr(ast, tokens, true, source)?;
    expect(Token::LBrace, ast, tokens)?;
    let body = parse_scope(ast, tokens, source)?;
    let else_body = if tokens.peek()?.0 == Token::Else {
        tokens.next();
        if tokens.peek()?.0 == Token::If {
            let Some(stmt) = parse_if(ast, tokens, source, skip_semi) else {
                skip_to(tokens, &[Token::RBrace]);
                return None;
            };

            Some(vec![stmt])
        } else {
            expect(Token::LBrace, ast, tokens)?;
            let else_body = parse_scope(ast, tokens, source)?;
            Some(else_body)
        }
    } else {
        None
    };
    *skip_semi = true;
    Some(Statement::If {
        expr,
        body,
        else_body,
    })
}

// Struct literals cause ambiguity in cases such as `if identifier {` so they are disabled in
// conditions
fn parse_expr(
    ast: &mut ParsedFile<'_>,
    tokens: TokenIter,
    condition: bool,
    source: &str,
) -> Option<Expr> {
    parse_expr_int(ast, tokens, 0, condition, source)
}

fn parse_expr_int(
    ast: &mut ParsedFile<'_>,
    tokens: TokenIter,
    min_bp: u8,
    condition: bool,
    source: &str,
) -> Option<Expr> {
    let unary_op_token = tokens.peek()?;
    let unary_op = match unary_op_token.0 {
        Token::Minus => Some(UnaryOp::Minus),
        Token::Bang => Some(UnaryOp::Not),
        Token::Ampersand => Some(UnaryOp::AddressOf),
        Token::Asterisk => Some(UnaryOp::Deref),
        _ => None,
    };

    // Handle unary op binding power so that !a.b works correctly
    let mut lhs = if let Some(op) = unary_op {
        let token = tokens.next().unwrap();
        let expr = parse_expr_int(ast, tokens, UNARY_RBP, condition, source)?;
        let span = token.1.start..expr.span.end;
        Expr {
            kind: ExprKind::Unary {
                expr: Box::new(expr),
                op,
            },
            span,
        }
    } else {
        parse_expr_atom(ast, tokens, condition, source)?
    };

    while let Some(op) = parse_binary_op(tokens) {
        let (lbp, rbp) = binding_power(op);
        if lbp < min_bp {
            break;
        }
        tokens.next();

        match op {
            BinaryOp::Index => {
                let index = parse_expr_int(ast, tokens, 0, condition, source);
                let Some(index) = index else {
                    skip_to(tokens, &[Token::RBracket]);
                    continue;
                };
                let token = expect(Token::RBracket, ast, tokens)?;

                let span = lhs.span.start..token.1.end;
                lhs = Expr {
                    kind: ExprKind::Index {
                        expr: Box::new(lhs),
                        index: Box::new(index),
                    },
                    span,
                }
            }
            BinaryOp::Call => {
                let mut args = Vec::new();

                while tokens.peek()?.0 != Token::RParen {
                    if let Some(expr) = parse_expr(ast, tokens, condition, source) {
                        args.push(expr);
                    } else {
                        skip_to(tokens, &[Token::Comma, Token::RParen])?;
                    }

                    if tokens.peek()?.0 == Token::RParen {
                        break;
                    }

                    expect(Token::Comma, ast, tokens);
                }
                let token = tokens.next()?;
                let span = lhs.span.start..token.1.end;

                lhs = Expr {
                    kind: ExprKind::Call {
                        lhs: Box::new(lhs),
                        args,
                    },
                    span,
                }
            }
            BinaryOp::FieldAccess => {
                let token = expect(Token::Ident, ast, tokens)?;
                let span = lhs.span.start..token.1.end;
                lhs = Expr {
                    kind: ExprKind::Field {
                        expr: Box::new(lhs),
                        member: token.1.clone(),
                    },
                    span,
                }
            }
            BinaryOp::Cast => {
                let ty = parse_type(ast, tokens, source)?;
                let span = lhs.span.start..ty.1.end;
                lhs = Expr {
                    kind: ExprKind::Cast {
                        expr: Box::new(lhs),
                        ty: ty.0,
                    },
                    span,
                }
            }
            _ => {
                let rhs = parse_expr_int(ast, tokens, rbp, condition, source)?;

                let span = lhs.span.start..rhs.span.end;
                lhs = Expr {
                    kind: ExprKind::Binary {
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                        op,
                    },
                    span,
                }
            }
        }
    }

    Some(lhs)
}

const UNARY_RBP: u8 = 13;

fn binding_power(op: BinaryOp) -> (u8, u8) {
    use ArithmeticOp::*;
    use BinaryOp::*;
    match op {
        FieldAccess => (16, 15),
        Index | Call => (14, 0),
        // Unary is above cast, but below indexing
        Cast => (11, 10),
        Arithmetic(Mul | Div | Rem) => (9, 8),
        Arithmetic(Add | Sub) => (7, 6),
        Comparison(_) => (5, 4),
        Boolean(_) => (3, 2),
        Assign | ArithmeticAssign(_) => (0, 1),
    }
}

fn parse_binary_op(tokens: TokenIter) -> Option<BinaryOp> {
    use ArithmeticOp::*;
    use BinaryOp::*;
    use BooleanOp::*;
    use ComparisonOp::*;
    match tokens.peek()?.0 {
        Token::Plus => Some(Arithmetic(Add)),
        Token::Minus => Some(Arithmetic(Sub)),
        Token::Asterisk => Some(Arithmetic(Mul)),
        Token::Slash => Some(Arithmetic(Div)),
        Token::Percent => Some(Arithmetic(Rem)),

        Token::EqEq => Some(Comparison(Eq)),
        Token::Gt => Some(Comparison(Greater)),
        Token::Lt => Some(Comparison(Less)),
        Token::Gte => Some(Comparison(GreaterEq)),
        Token::Lte => Some(Comparison(LessEq)),
        Token::NotEq => Some(Comparison(NotEq)),

        Token::And => Some(Boolean(And)),
        Token::Or => Some(Boolean(Or)),

        Token::Eq => Some(Assign),

        Token::PlusEq => Some(ArithmeticAssign(Add)),
        Token::MinusEq => Some(ArithmeticAssign(Sub)),
        Token::AsteriskEq => Some(ArithmeticAssign(Mul)),
        Token::SlashEq => Some(ArithmeticAssign(Div)),
        Token::PercentEq => Some(ArithmeticAssign(Rem)),

        Token::LBracket => Some(Index),
        Token::LParen => Some(Call),
        Token::Period => Some(FieldAccess),
        Token::As => Some(Cast),

        _ => None,
    }
}

fn parse_expr_atom(
    ast: &mut ParsedFile<'_>,
    tokens: TokenIter,
    condition: bool,
    source: &str,
) -> Option<Expr> {
    let literal_token = tokens.peek()?;
    let expr = match literal_token.0 {
        Token::IntLit => Some(ExprKind::IntLiteral(literal_token.1.clone())),
        Token::CharLit => Some(ExprKind::CharLiteral(literal_token.1.clone())),
        Token::True => Some(ExprKind::BoolLiteral(true)),
        Token::False => Some(ExprKind::BoolLiteral(false)),
        Token::FloatLit => Some(ExprKind::FloatLiteral(literal_token.1.clone())),
        Token::StringLiteral => {
            parse_string_literal(&source[literal_token.1.start + 1..literal_token.1.end - 1])
        }
        Token::Ident => {
            let ident = literal_token.1.clone();

            tokens.next();
            if !condition && tokens.peek()?.0 == Token::LBrace {
                tokens.next();

                let mut fields = Vec::new();

                while tokens.peek()?.0 != Token::RBrace {
                    if let Some(field) = parse_field_expr(ast, tokens, source) {
                        fields.push(field);
                    } else {
                        skip_to(tokens, &[Token::Comma, Token::RBrace])?;
                    }

                    if tokens.peek()?.0 == Token::RBrace {
                        break;
                    }

                    expect(Token::Comma, ast, tokens);
                }
                let token = tokens.next()?;

                let span = ident.start..token.1.end;
                return Some(Expr {
                    kind: ExprKind::StructLiteral { ident, fields },
                    span,
                });
            }
            return Some(Expr {
                kind: ExprKind::Identifier(ident.clone()),
                span: ident.clone(),
            });
        }
        Token::LParen => {
            tokens.next();
            let expr = parse_expr(ast, tokens, false, source)?;
            expect(Token::RParen, ast, tokens)?;
            return Some(expr);
        }
        Token::LBracket => {
            let start = tokens.next().unwrap();
            let mut exprs = Vec::new();
            loop {
                if let Some(expr) = parse_expr(ast, tokens, condition, source) {
                    exprs.push(expr);
                } else {
                    skip_to(tokens, &[Token::Comma, Token::RBracket])?;
                }

                if tokens.peek()?.0 == Token::RBracket {
                    break;
                }

                expect(Token::Comma, ast, tokens);
            }
            let end = tokens.next().unwrap();

            return Some(Expr {
                kind: ExprKind::ArrayLiteral(exprs),
                span: start.1.start..end.1.end,
            });
        }
        _ => {
            //TODO expected expression or a statement?
            ast.diagnostics.push(Diagnostic::ExpectedExpression {
                unexpected: literal_token.0,
                range: literal_token.1.clone(),
            });
            None
        }
    };

    if let Some(kind) = expr {
        let span = literal_token.1.clone();
        tokens.next();
        Some(Expr { kind, span })
    } else {
        None
    }
}

fn parse_string_literal(literal: &str) -> Option<ExprKind> {
    let mut result = String::new();

    let mut iter = literal.chars();
    while let Some(c) = iter.next() {
        if c == '\\' {
            let c = match iter.next()? {
                '0' => '\0',
                't' => '\t',
                'n' => '\n',
                'r' => '\r',
                '"' => '"',
                '\'' => '\'',
                '\\' => '\\',
                _ => todo!(),
            };
            result.push(c);
        } else {
            result.push(c);
        }
    }

    Some(ExprKind::StringLiteral(result))
}

fn parse_field_expr(
    ast: &mut ParsedFile<'_>,
    tokens: TokenIter,
    source: &str,
) -> Option<(Range<usize>, Expr)> {
    let ident = expect(Token::Ident, ast, tokens)?;
    expect(Token::Colon, ast, tokens)?;
    let expr = parse_expr(ast, tokens, false, source)?;

    Some((ident.1, expr))
}
