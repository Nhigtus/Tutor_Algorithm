//! Tipos y programa ya analizado. Los tamaños son los de un sistema de 64 bits.

use std::cell::Cell;
use std::rc::Rc;

pub type Ty = Rc<Type>;

#[derive(Debug, PartialEq)]
pub enum Type {
    Void,
    Bool,
    Int { size: u8, signed: bool, ch: bool },
    Float(u8),
    Ptr(Ty),
    Array(Ty, usize),
    /// Arreglo cuyo largo se conoce al ejecutar; el número es su lugar en `Func::vlas`.
    Vla(Ty, usize),
    Struct(usize),
    Func(Rc<FuncTy>),
}

#[derive(Debug, PartialEq)]
pub struct FuncTy {
    pub ret: Ty,
    pub params: Vec<(Ty, Option<Rc<str>>)>,
    pub variadic: bool,
    /// `int f()`: no dice qué recibe.
    pub open: bool,
}

pub const INT: Type = Type::Int { size: 4, signed: true, ch: false };
pub const CHAR: Type = Type::Int { size: 1, signed: true, ch: true };

impl Type {
    pub fn is_int(&self) -> bool {
        matches!(self, Type::Int { .. } | Type::Bool)
    }
    pub fn is_num(&self) -> bool {
        self.is_int() || matches!(self, Type::Float(_))
    }
    pub fn is_ptr(&self) -> bool {
        matches!(self, Type::Ptr(_))
    }
    pub fn is_array(&self) -> bool {
        matches!(self, Type::Array(..) | Type::Vla(..))
    }
    pub fn is_char(&self) -> bool {
        matches!(self, Type::Int { size: 1, .. })
    }
    /// Lo que hay detrás de un puntero o dentro de un arreglo.
    pub fn inner(&self) -> Option<&Ty> {
        match self {
            Type::Ptr(t) | Type::Array(t, _) | Type::Vla(t, _) => Some(t),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub struct Field {
    pub name: Rc<str>,
    pub ty: Ty,
    pub off: usize,
    /// En algún lugar se usa con corchetes: es un arreglo, no un solo dato.
    pub list: Cell<bool>,
}

#[derive(Debug, Default)]
pub struct Struct {
    pub name: String,
    pub union: bool,
    pub fields: Vec<Field>,
    pub size: usize,
    pub align: usize,
    pub complete: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Shl,
    Shr,
    And,
    Or,
    Xor,
    Lt,
    Gt,
    Le,
    Ge,
    Eq,
    Ne,
}

impl Op {
    pub fn is_cmp(self) -> bool {
        self as u8 >= Op::Lt as u8
    }
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub k: K,
    pub ty: Ty,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub enum K {
    Int(i64),
    Float(f64),
    Str(usize),
    Local(usize),
    Global(usize),
    Func(usize),
    Deref(Box<Expr>),
    Index(Box<Expr>, Box<Expr>),
    /// Objeto, estructura y número de campo.
    Member(Box<Expr>, usize, usize),
    Addr(Box<Expr>),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    BitNot(Box<Expr>),
    /// Los dos lados ya tienen el mismo tipo.
    Bin(Op, Box<Expr>, Box<Expr>),
    PtrAdd(Box<Expr>, Box<Expr>, bool),
    PtrDiff(Box<Expr>, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Cond(Box<Expr>, Box<Expr>, Box<Expr>),
    Comma(Box<Expr>, Box<Expr>),
    Assign(Box<Expr>, Box<Expr>),
    /// Operación, destino, valor y tipo en el que se calcula.
    AssignOp(Op, Box<Expr>, Box<Expr>, Ty),
    /// Aumenta (true) o disminuye, y si devuelve el valor nuevo (true) o el viejo.
    Step(Box<Expr>, bool, bool),
    Cast(Box<Expr>),
    Call(Box<Expr>, Vec<Expr>),
    Compound(usize, Rc<Init>),
    SizeOf(Ty),
}

#[derive(Debug, Clone)]
pub enum Init {
    One(Expr),
    /// Posición en bytes y valor de cada dato; lo que falta vale cero.
    Many(Vec<(usize, Expr)>),
}

#[derive(Debug)]
pub struct Stmt {
    pub s: S,
    pub line: usize,
}

#[derive(Debug)]
pub enum S {
    Expr(Expr),
    Decl(Vec<(usize, Option<Init>)>),
    /// Instrucciones y las variables que nacen y mueren con el bloque.
    Block(Vec<Stmt>, std::ops::Range<usize>),
    If(Expr, Box<Stmt>, Option<Box<Stmt>>),
    While(Expr, Box<Stmt>),
    Do(Box<Stmt>, Expr),
    For(Option<Box<Stmt>>, Option<Expr>, Option<Expr>, Box<Stmt>, std::ops::Range<usize>),
    /// Valor (`None` es default) y dónde empieza cada caso dentro del cuerpo.
    Switch(Expr, Vec<(Option<i64>, usize)>, Vec<Stmt>, std::ops::Range<usize>),
    Break,
    Continue,
    Return(Option<Expr>),
    Empty,
}

#[derive(Debug)]
pub struct Var {
    pub name: Rc<str>,
    pub ty: Ty,
    pub list: Cell<bool>,
}

#[derive(Debug)]
pub struct Func {
    pub name: Rc<str>,
    pub ty: Rc<FuncTy>,
    pub vars: Vec<Var>,
    pub vlas: Vec<Expr>,
    pub body: Option<Stmt>,
    pub line: usize,
    pub end: usize,
    /// Viene de la biblioteca estándar.
    pub lib: bool,
}

#[derive(Debug, Default)]
pub struct Program {
    pub funcs: Vec<Func>,
    pub globals: Vec<(Var, Option<Init>)>,
    pub strings: Vec<Rc<[u8]>>,
    pub structs: Vec<Struct>,
}

impl Program {
    /// Tamaño y alineación. `None` si el tipo está incompleto o depende de la ejecución.
    pub fn layout(&self, t: &Type) -> Option<(usize, usize)> {
        Some(match t {
            Type::Void | Type::Func(_) => (1, 1),
            Type::Bool => (1, 1),
            Type::Int { size, .. } | Type::Float(size) => (*size as usize, *size as usize),
            Type::Ptr(_) => (8, 8),
            Type::Array(e, n) => {
                let (s, a) = self.layout(e)?;
                (s.checked_mul(*n)?, a)
            }
            Type::Vla(..) => return None,
            Type::Struct(i) => {
                let s = &self.structs[*i];
                if !s.complete {
                    return None;
                }
                (s.size, s.align)
            }
        })
    }

    /// Nombre del tipo como se escribe en C.
    pub fn show(&self, t: &Type) -> String {
        match t {
            Type::Void => "void".into(),
            Type::Bool => "bool".into(),
            Type::Int { ch: true, .. } => "char".into(),
            Type::Int { size, signed, .. } => {
                let n = ["char", "short", "int", "long"][size.trailing_zeros() as usize];
                if *signed { n.into() } else { format!("unsigned {n}") }
            }
            Type::Float(4) => "float".into(),
            Type::Float(_) => "double".into(),
            Type::Ptr(t) => match &**t {
                Type::Func(_) => "puntero a función".into(),
                t => format!("{}*", self.show(t)),
            },
            Type::Array(t, n) => format!("{}[{n}]", self.show(t)),
            Type::Vla(t, _) => format!("{}[]", self.show(t)),
            Type::Struct(i) => self.structs[*i].name.clone(),
            Type::Func(_) => "función".into(),
        }
    }
}
