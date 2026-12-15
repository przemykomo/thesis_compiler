use std::{collections::HashMap, ops::Range};

use crate::diagnostics::Diagnostic;

#[derive(Debug, Clone, PartialEq)]
pub struct Span<T> {
    pub val: T,
    pub span: Range<usize>,
}

#[derive(Debug)]
pub struct ParsedFile<'a> {
    pub functions: HashMap<&'a str, FnDecl>,
    pub structs: HashMap<&'a str, StructDecl>,
    pub unions: HashMap<&'a str, StructDecl>,
    pub globals: HashMap<&'a str, Global>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug)]
pub struct StructDecl {
    pub ident: Range<usize>,
    pub fields: Vec<FieldDecl>,
}

#[derive(Debug)]
pub struct FnDecl {
    pub ident: Range<usize>,
    pub return_ty: Type,
    pub args: Vec<FieldDecl>,
    pub variadic: bool,
    pub body: Option<Vec<Statement>>,
}

#[derive(Debug, Clone)]
pub struct Global {
    pub ident: Range<usize>,
    pub ty: Type,
    pub ext: bool
}

#[derive(Debug, Clone)]
pub struct FieldDecl {
    pub ident: Range<usize>,
    pub ty: Type,
}

#[derive(Debug, Clone)]
pub enum Type {
    UnsizedInt,
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,

    UnsizedFloat,
    F32,
    F64,

    Char,
    Pointer(Box<Type>),
    Fn {
        args: Vec<FieldDecl>,
        variadic: bool,
        return_ty: Box<Type>,
    },
    Boolean,
    Void,
    Custom(Range<usize>),
    Struct(Range<usize>),
    Union(Range<usize>),
    Array(Box<Type>, usize),
}

impl Type {
    pub fn eq(&self, other: &Type, source: &str) -> bool {
        use Type::*;
        match (self, other) {
            (UnsizedInt, UnsizedInt)
            | (I8, I8)
            | (U8, U8)
            | (I16, I16)
            | (U16, U16)
            | (I32, I32)
            | (U32, U32)
            | (I64, I64)
            | (U64, U64)
            | (UnsizedFloat, UnsizedFloat)
            | (F32, F32)
            | (F64, F64)
            | (Char, Char)
            | (Boolean, Boolean)
            | (Void, Void) => true,
            (Pointer(l), Pointer(r)) => l.eq(r, source),
            (
                Fn {
                    args,
                    variadic,
                    return_ty,
                },
                Fn {
                    args: args2,
                    variadic: variadic2,
                    return_ty: ret2,
                },
            ) => {
                for (l, r) in args.iter().zip(args2) {
                    if !l.ty.eq(&r.ty, source) {
                        return false;
                    }
                }

                *variadic == *variadic2 && return_ty.eq(ret2, source)
            }
            (Struct(l), Struct(r)) => &source[l.clone()] == &source[r.clone()],
            (Union(l), Union(r)) => &source[l.clone()] == &source[r.clone()],
            (Array(ty, len), Array(ty2, len2)) => *len == *len2 && ty.eq(ty2, source),
            _ => false,
        }
    }

    pub fn is_numeric(&self) -> bool {
        use Type::*;
        matches!(
            self,
            UnsizedInt | I8 | U8 | I16 | U16 | I32 | U32 | I64 | U64 | UnsizedFloat | F32 | F64
        )
    }

    pub fn is_int_char_bool(&self) -> bool {
        use Type::*;
        matches!(
            self,
            UnsizedInt | I8 | U8 | I16 | U16 | I32 | U32 | I64 | U64 | Char | Boolean
        )
    }

    pub fn is_int(&self) -> bool {
        use Type::*;
        matches!(
            self,
            UnsizedInt | I8 | U8 | I16 | U16 | I32 | U32 | I64 | U64
        )
    }

    pub fn is_signed(&self) -> bool {
        use Type::*;
        matches!(self, I8 | I16 | I32 | I64)
    }

    pub fn is_float(&self) -> bool {
        use Type::*;
        // UnsizedInt can be promoted to a float TODO make it clearer
        matches!(self, UnsizedInt | UnsizedFloat | F32 | F64)
    }

    pub fn is_scalar(&self) -> bool {
        !matches!(self, Type::Struct(_) | Type::Union(_) | Type::Array(_, _))
    }
}

#[derive(Debug)]
pub enum Statement {
    Let {
        ident: Range<usize>,
        expr: Option<Expr>,
        ty: Option<Type>,
    },
    If {
        expr: Expr,
        body: Vec<Statement>,
        else_body: Option<Vec<Statement>>,
    },
    While {
        expr: Expr,
        body: Vec<Statement>,
    },
    Return {
        span: Range<usize>,
        expr: Option<Expr>,
    },
    Break(Range<usize>),
    Continue(Range<usize>),
    Expr(Expr),
}

#[derive(Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Range<usize>,
}

// FieldExpr can't be moved into BinaryExpr, since the rhs must be an identifier of a member, not a
// generic expression
// TODO Maybe just remove ranges from here as Expr has a range already?
#[derive(Debug)]
pub enum ExprKind {
    IntLiteral(Range<usize>),
    CharLiteral(Range<usize>),
    BoolLiteral(bool),
    FloatLiteral(Range<usize>),
    // Owned cause it gets converted into CString anyway
    StringLiteral(String),
    Call {
        lhs: Box<Expr>,
        args: Vec<Expr>,
    },
    Binary {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
        op: BinaryOp,
    },
    Unary {
        expr: Box<Expr>,
        op: UnaryOp,
    },
    Cast {
        expr: Box<Expr>,
        ty: Type,
    },
    StructLiteral {
        ident: Range<usize>,
        fields: Vec<(Range<usize>, Expr)>,
    },
    Identifier(Range<usize>),
    Field {
        expr: Box<Expr>,
        member: Range<usize>,
    },
    //TODO: This might be just merged into the Binary expression
    Index {
        expr: Box<Expr>,
        index: Box<Expr>,
    },
    ArrayLiteral(Vec<Expr>),
}

// No bitwise operator for now
#[derive(Debug, Clone, PartialEq, Copy)]
pub enum BinaryOp {
    Arithmetic(ArithmeticOp),
    Comparison(ComparisonOp),
    Boolean(BooleanOp),
    Assign,
    ArithmeticAssign(ArithmeticOp),

    // Special operators to make expr parser simpler
    Index,
    Call,
    FieldAccess,
    Cast,
}

#[derive(Debug, Clone, PartialEq, Copy)]
pub enum ArithmeticOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

#[derive(Debug, Clone, PartialEq, Copy)]
pub enum ComparisonOp {
    Eq,
    Greater,
    Less,
    GreaterEq,
    LessEq,
    NotEq,
}

#[derive(Debug, Clone, PartialEq, Copy)]
pub enum BooleanOp {
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq, Copy)]
pub enum UnaryOp {
    Minus,
    Not,
    AddressOf,
    Deref,
}
