//! Bloques que se pueden crear. Para agregar uno: una línea aquí, con el código
//! que genera. Las pruebas comprueban que sea válido.

use super::blocks::{Block, Program};
use crate::lang::Lang;
use std::sync::OnceLock;

pub struct Template {
    pub name: &'static str,
    pub source: &'static str,
    /// Va fuera de las funciones.
    pub top: bool,
}

macro_rules! templates {
    ($($name:literal => $source:literal $(, $top:literal)?;)*) => {
        &[$(Template { name: $name, source: $source, top: false $(|| $top)? }),*]
    };
}

const PYTHON: &[Template] = templates! {
    "variable" => "x = 0";
    "aumentar" => "x += 1";
    "lista" => "lista = [5, 2, 8]";
    "matriz" => "matriz = [[0] * 5 for _ in range(4)]";
    "diccionario" => "datos = {\"a\": 1}";
    "si" => "if x > 0:\n    pass";
    "si / si no" => "if x > 0:\n    pass\nelse:\n    pass";
    "repetir n veces" => "for i in range(10):\n    pass";
    "para cada" => "for elemento in lista:\n    pass";
    "mientras" => "while x > 0:\n    pass";
    "función" => "def funcion(a, b):\n    return a";
    "llamar función" => "funcion(1, 2)";
    "devolver" => "return x";
    "mostrar" => "print(\"hola\")";
    "pedir dato" => "dato = input(\"Dato: \")";
    "salir del ciclo" => "break";
    "comentario" => "# nota";
};

const C: &[Template] = templates! {
    "variable" => "int x = 0;";
    "aumentar" => "x++;";
    "arreglo" => "int v[5] = {5, 2, 8, 1, 9};";
    "matriz" => "int m[4][5] = {0};";
    "puntero" => "int *p = &x;";
    "pedir memoria" => "int *datos = malloc(10 * sizeof(int));";
    "si" => "if (x > 0) {\n}";
    "si / si no" => "if (x > 0) {\n} else {\n}";
    "para" => "for (int i = 0; i < 10; i++) {\n}";
    "mientras" => "while (x > 0) {\n}";
    "repetir mientras" => "do {\n    x--;\n} while (x > 0);";
    "según" => "switch (x) {\n    case 1:\n        break;\n    default:\n        break;\n}";
    "función" => "int funcion(int a, int b) {\n    return a;\n}", true;
    "estructura" => "typedef struct Nodo {\n    int dato;\n    struct Nodo *sig;\n} Nodo;", true;
    "llamar función" => "funcion(1, 2);";
    "devolver" => "return x;";
    "mostrar" => "printf(\"%d\\n\", x);";
    "pedir dato" => "scanf(\"%d\", &x);";
    "salir del ciclo" => "break;";
    "comentario" => "// nota";
};

/// Las plantillas con su bloque ya listo; se analizan una sola vez.
pub fn blocks(lang: Lang) -> &'static [(&'static Template, Block)] {
    static READY: [OnceLock<Vec<(&Template, Block)>>; 2] = [OnceLock::new(), OnceLock::new()];
    READY[lang as usize].get_or_init(|| all(lang).iter().map(|t| (t, block(lang, t))).collect())
}

pub fn all(lang: Lang) -> &'static [Template] {
    match lang {
        Lang::Python => PYTHON,
        Lang::C => C,
    }
}

/// Cómo se ve la plantilla. En C, casi todo solo tiene sentido dentro de una función.
fn block(lang: Lang, t: &Template) -> Block {
    let wrap = lang == Lang::C && !t.top;
    let src = if wrap { format!("void f() {{\n{}\n}}", t.source) } else { t.source.into() };
    let mut p = Program::parse(lang, &src).unwrap_or_else(|l| panic!("plantilla «{}» inválida en la línea {l}", t.name));
    if wrap { p.blocks[0].sections[0].body.remove(0) } else { p.blocks.remove(0) }
}
