//! Bloques que se pueden crear. Para agregar uno: una línea aquí, con el Python
//! que genera. Las pruebas comprueban que sea válido.

pub struct Template {
    pub name: &'static str,
    pub source: &'static str,
}

macro_rules! templates {
    ($($name:literal => $source:literal;)*) => { &[$(Template { name: $name, source: $source }),*] };
}

pub const ALL: &[Template] = templates! {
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
