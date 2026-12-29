//! Explica en español los errores más comunes de Python.

use super::trace::ErrorInfo;

pub fn explain(e: &ErrorInfo) -> String {
    let hint = match e.class.as_str() {
        "SyntaxError" => "Python no entiende cómo está escrita esta línea. Revisa paréntesis, comillas y dos puntos.",
        "IndentationError" | "TabError" => "La sangría no es correcta. Lo que va dentro de un bloque lleva 4 espacios más.",
        "NameError" => "Usas un nombre que todavía no existe. Revisa si está bien escrito o si falta darle valor.",
        "UnboundLocalError" => "Usas una variable de la función antes de darle valor. Si es global, puede faltar «global».",
        "IndexError" => "Pides una posición que no existe. Recuerda que se cuenta desde 0 hasta longitud - 1.",
        "KeyError" => "Esa clave no está en el diccionario. Puedes comprobarlo antes con «in» o usar .get().",
        "TypeError" => "La operación no sirve para ese tipo de dato, o faltan o sobran argumentos.",
        "ValueError" => "El tipo es correcto, pero el valor no sirve para esta operación.",
        "AttributeError" => "Ese objeto no tiene ese atributo o método. Si dice NoneType, la variable vale None.",
        "ZeroDivisionError" => "Estás dividiendo entre cero.",
        "RecursionError" => "La función se llama a sí misma sin parar. Revisa el caso base y que cada llamada se acerque a él.",
        "ModuleNotFoundError" | "ImportError" => "Ese módulo no está instalado en tu Python.",
        "AssertionError" => "Una comprobación con «assert» no se cumplió.",
        _ => "",
    };
    let place = if e.line > 0 { format!(" en la línea {}", e.line) } else { String::new() };
    let mut s = format!("{}{place}: {}", e.class, e.message);
    if !hint.is_empty() {
        s.push('\n');
        s.push_str(hint);
    }
    s
}
