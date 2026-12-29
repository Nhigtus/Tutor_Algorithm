//! Lenguajes que entiende la app.

use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Lang {
    #[default]
    Python,
    C,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::Python, Lang::C];

    pub fn name(self) -> &'static str {
        match self {
            Lang::Python => "Python",
            Lang::C => "C",
        }
    }
    pub fn extension(self) -> &'static str {
        match self {
            Lang::Python => "py",
            Lang::C => "c",
        }
    }
    pub fn from_path(p: &Path) -> Option<Lang> {
        match p.extension()?.to_str()?.to_lowercase().as_str() {
            "py" => Some(Lang::Python),
            "c" | "h" => Some(Lang::C),
            _ => None,
        }
    }
    pub fn starter(self) -> &'static str {
        match self {
            Lang::Python => "# Escribe tu algoritmo aquí o abre uno en la biblioteca.\n\n",
            Lang::C => "#include <stdio.h>\n\nint main(void) {\n    printf(\"Hola\\n\");\n    return 0;\n}\n",
        }
    }
    /// ¿Lo que sigue en este renglón es un comentario?
    pub fn is_comment(self, rest: &str) -> bool {
        match self {
            Lang::Python => rest.starts_with('#'),
            Lang::C => rest.starts_with("//") || (rest.starts_with("/*") && rest.trim_end().ends_with("*/")),
        }
    }
}
