//! C sin compilador: se analiza y se ejecuta aquí mismo.
//!
//!   lex.rs     texto → piezas, con #include, #define y #if
//!   parse.rs   piezas → programa con los tipos comprobados
//!   exec.rs    lo ejecuta y anota cada paso
//!   memory.rs  la memoria, que sabe qué está vivo y qué tiene valor
//!   record.rs  memoria → los mismos datos que usa Python
//!
//! Los tamaños y resultados siguen a gcc en 64 bits. `pruebas/c` tiene programas
//! con la salida que da gcc, y las pruebas comparan contra ella.

mod exec;
mod format;
mod headers;
mod lex;
mod library;
mod memory;
mod parse;
mod record;
mod types;

pub use exec::Io;
pub use record::Batch;

use exec::{Machine, Stop};
use record::Recorder;

pub enum End {
    /// Código de salida y, si quedó memoria sin liberar, el aviso.
    Ok(i32, Option<String>),
    Limit,
    Killed,
    Error { class: String, msg: String, line: usize },
}

/// Necesita una pila grande: la recursión del usuario también ocupa la nuestra.
pub const STACK: usize = 256 << 20;

pub fn run(src: &str, max_steps: usize, io: &mut dyn Io) -> End {
    let error = |f: lex::Fail| End::Error { class: f.class.into(), msg: f.msg, line: f.line };
    let program = match parse::parse(src) {
        Ok(p) => p,
        Err(f) => return error(f),
    };
    let mut m = Machine::new(&program, Recorder::new(max_steps), io);
    let r = m.run();
    let end = match r {
        Ok(code) | Err(Stop::Exit(code)) => {
            let last = m.finish();
            let (n, bytes) = m.mem.leaks();
            let leak = (n > 0).then(|| {
                let what = if n == 1 { "Quedó 1 bloque".into() } else { format!("Quedaron {n} bloques") };
                format!("{what} de memoria sin liberar ({bytes} bytes). Falta llamar a free.")
            });
            match last {
                Err(Stop::Limit) => End::Limit,
                _ => End::Ok(code, leak),
            }
        }
        Err(Stop::Limit) => End::Limit,
        Err(Stop::Killed) => End::Killed,
        Err(Stop::Err(f)) => error(f),
    };
    m.rec.flush(m.io);
    end
}

/// Un parámetro, para saber qué datos se le pueden fabricar.
pub struct Param {
    /// Tipo de cada elemento, si recibe un arreglo.
    pub elem: Option<String>,
    /// Es una tabla: `int m[N][N]`.
    pub rows: bool,
    pub text: String,
}

pub struct Signature {
    pub name: String,
    pub params: Vec<Param>,
}

/// Las funciones que escribió el usuario.
pub fn functions(src: &str) -> Result<Vec<Signature>, String> {
    use types::Type;
    let p = parse::parse(src).map_err(|f| format!("Línea {}: {}", f.line, f.msg))?;
    let param = |t: &types::Ty| {
        let (elem, rows) = match &**t {
            Type::Ptr(e) => match &**e {
                Type::Array(x, _) | Type::Vla(x, _) => (Some(p.show(x)), true),
                Type::Void | Type::Func(_) => (None, false),
                e => (Some(p.show(e)), false),
            },
            _ => (None, false),
        };
        Param { elem, rows, text: p.show(t) }
    };
    let mine = p.funcs.iter().filter(|f| !f.lib);
    Ok(mine.map(|f| Signature { name: f.name.to_string(), params: f.ty.params.iter().map(|(t, _)| param(t)).collect() }).collect())
}

/// Cuántas líneas ejecutan las funciones del programa, sin contar `main`.
/// `None` si pasa de `max`. Es mucho más rápido que anotar cada paso.
pub fn count(src: &str, max: usize, io: &mut dyn Io) -> Result<Option<usize>, String> {
    let program = parse::parse(src).map_err(|f| format!("{}: {}", f.class, f.msg))?;
    let mut m = Machine::new(&program, Recorder::counter(max), io);
    m.max_depth = 6000;
    m.mem.forget = true;
    match m.run() {
        Ok(_) | Err(Stop::Exit(_)) => Ok(Some(m.rec.counted())),
        Err(Stop::Limit | Stop::Killed) => Ok(None),
        Err(Stop::Err(f)) => Err(format!("{}: {}", f.class, f.msg)),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Junta la salida; escribe en ella lo que se «teclea», como hace la ventana.
    #[derive(Default)]
    pub struct Keep {
        pub batch: Batch,
        pub input: std::collections::VecDeque<String>,
    }
    impl Io for Keep {
        fn batch(&mut self, b: Batch) -> bool {
            self.batch.values.extend(b.values);
            self.batch.frames.extend(b.frames);
            self.batch.steps.extend(b.steps);
            self.batch.blocks.extend(b.blocks);
            self.batch.maps.extend(b.maps);
            self.batch.output.push_str(&b.output);
            true
        }
        fn read_line(&mut self) -> Option<String> {
            self.input.pop_front()
        }
    }

    pub fn play(src: &str, input: &str) -> (Keep, End) {
        let mut io = Keep { input: input.lines().map(String::from).collect(), ..Default::default() };
        let src = src.to_string();
        // En modo de pruebas cada llamada ocupa mucho más.
        std::thread::scope(|s| {
            std::thread::Builder::new()
                .stack_size(STACK)
                .spawn_scoped(s, move || {
                    let end = run(&src, 200_000, &mut io);
                    (io, end)
                })
                .unwrap()
                .join()
                .unwrap()
        })
    }

    #[test]
    fn mapa_de_memoria() {
        use crate::runner::trace::{Block, Zone};
        let src = "#include <stdlib.h>\ntypedef struct N { int v; struct N *sig; } N;\nint g = 7;\nvoid f(int *p) {\n    *p = 1;\n}\nint main(void) {\n    N *a = malloc(sizeof(N));\n    a->v = 5;\n    a->sig = malloc(sizeof(N));\n    int x[3] = {1, 2, 3};\n    int *m = &x[1];\n    f(m);\n    char *s = \"hola\";\n    free(a->sig);\n    a = NULL;\n    return 0;\n}\n";
        let (io, _) = play(src, "");
        let at = |line: usize| -> Vec<&Block> {
            let s = io.batch.steps.iter().find(|s| s.line == line).unwrap();
            io.batch.maps[s.memory.unwrap()].iter().map(|b| &io.batch.blocks[*b]).collect()
        };
        let named = |line: usize, n: &str| at(line).into_iter().find(|b| b.name == n).unwrap().clone();
        assert_eq!((named(5, "g").zone, named(5, "g").cells[0].text.as_str()), (Zone::Global, "7"));
        // Dentro de f, «p» señala la casilla 1 de «x», que es de main.
        let x = named(5, "x");
        assert_eq!((x.zone, named(5, "p").zone, named(5, "p").cells[0].to), (Zone::Stack(1), Zone::Stack(2), Some((x.base, 1))));
        // El segundo nodo se conoce por el puntero del primero, aunque malloc no dice de qué es.
        let heap: Vec<_> = at(11).into_iter().filter(|b| b.zone == Zone::Heap(8) || b.zone == Zone::Heap(10)).cloned().collect();
        assert_eq!(heap.len(), 2);
        assert!(heap.iter().all(|b| b.ty == "N" && b.bytes == 16 && b.cells.len() == 2));
        assert_eq!(heap.iter().filter(|b| b.cells[0].empty).count(), 1);
        assert_eq!(named(15, "s").cells[0].text, "\"hola\"");
        assert!(at(16).iter().any(|b| b.zone == Zone::Freed), "se nota lo liberado que todavía se señala");
        // Al final nadie señala el primer nodo: sigue ahí, perdido.
        let last = at(17);
        let lost: Vec<_> = last.iter().filter(|b| matches!(b.zone, Zone::Heap(_))).collect();
        assert_eq!(lost.len(), 1);
        assert!(!last.iter().flat_map(|b| &b.cells).any(|c| c.to.is_some_and(|t| t.0 == lost[0].base)));
    }

    #[test]
    fn igual_que_gcc() {
        let dir = std::env::var("PRUEBAS_C").unwrap_or("pruebas/c".into());
        let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path()).collect();
        files.sort();
        let mut bad = 0;
        for f in files.iter().filter(|f| f.extension().is_some_and(|e| e == "c")) {
            let read = |x: &str| std::fs::read_to_string(f.with_extension(x)).unwrap_or_default().replace("\r\n", "\n");
            let input = read("in");
            let (io, end) = play(&read("c"), &input);
            let mut got = io.batch.output;
            // gcc no repite en la salida lo que se teclea.
            for l in input.lines() {
                got = got.replacen(&format!("{l}\n"), "", 1);
            }
            if let End::Error { class, msg, line } = &end {
                println!("{}: línea {line}: {class}: {msg}", f.display());
                bad += 1;
            } else if got != read("txt") {
                bad += 1;
                for (a, b) in got.lines().zip(read("txt").lines()).filter(|(a, b)| a != b) {
                    println!("{}\n   aquí: {a}\n   gcc:  {b}", f.display());
                }
            }
        }
        assert_eq!(bad, 0);
    }

    /// (código, línea del error, parte del mensaje)
    const WRONG: &[(&str, usize, &str)] = &[
        ("#include <stdio.h>\nint main() {\n    int x = 5\n    printf(\"%d\", x);\n}", 3, "Falta «;»"),
        ("int main() {\n    int x = 1;\n    if (x == 1) {\n        x = 2;\n", 3, "nunca se cierra"),
        ("int main() {\n    y = 3;\n}", 2, "«y» no está declarada"),
        ("int main() {\n    printf(\"a\");\n}", 2, "#include <stdio.h>"),
        ("int main() {\n    int *p = malloc(4);\n}", 2, "#include <stdlib.h>"),
        ("int main() {\n    int *p = NULL;\n}", 2, "#include <stdlib.h>"),
        ("int main() {\n    int v[3] = {1, 2, 3};\n    return v[3];\n}", 3, "La posición 3 no existe en «v»: van de 0 a 2"),
        ("int f(int *a, int i) { return a[i]; }\nint main() {\n    int v[3] = {1, 2, 3};\n    return f(v, 5);\n}", 1, "La posición 5 no existe en «v»"),
        ("int f(int *a, int i) { return a[i]; }\nint main() {\n    int v[3] = {1, 2, 3};\n    return f(v, -1);\n}", 1, "La posición -1 no existe"),
        ("#include <stdlib.h>\nint main() {\n    int *p = NULL;\n    *p = 3;\n}", 4, "NULL"),
        ("#include <stdlib.h>\nstruct N { int d; struct N *s; };\nint main() {\n    struct N *p = NULL;\n    return p->s->d;\n}", 5, "NULL"),
        ("#include <stdlib.h>\nint main() {\n    int *p = malloc(4);\n    free(p);\n    *p = 1;\n}", 5, "ya se liberó"),
        ("#include <stdlib.h>\nint main() {\n    int *p = malloc(4);\n    free(p);\n    free(p);\n}", 5, "ya se había liberado"),
        ("#include <stdlib.h>\nint main() {\n    int x;\n    free(&x);\n}", 4, "no viene de malloc"),
        ("int *f() { int x = 3; return &x; }\nint main() {\n    int *p = f();\n    return *p;\n}", 4, "«x», que ya no existe"),
        ("int main() {\n    int s;\n    s = s + 1;\n    return s;\n}", 3, "«s» todavía no tiene un valor"),
        ("int main() {\n    int v[2];\n    v[0] = 1;\n    return v[1];\n}", 4, "«v[1]» todavía no tiene"),
        ("int main() {\n    int a = 0;\n    return 5 / a;\n}", 3, "dividir entre cero"),
        ("int f(int n) { return f(n + 1); }\nint main() { return f(0); }", 1, "caso base"),
        ("#include <stdio.h>\nint main() {\n    int x;\n    scanf(\"%d\", x);\n}", 4, "te falta un «&»"),
        ("#include <stdio.h>\nint main() {\n    double x;\n    scanf(\"%f\", &x);\n}", 4, "usa %lf"),
        ("#include <stdio.h>\nint main() {\n    printf(\"%d\", 3.5);\n}", 3, "usa %f"),
        ("#include <stdio.h>\nint main() {\n    printf(\"%d %d\", 3);\n}", 3, "le falta el dato"),
        ("int f(int a, int b) { return a; }\nint main() { return f(1); }", 2, "f() recibe 2 y le diste 1"),
        ("struct P { int x; };\nint main() {\n    struct P p;\n    p.y = 1;\n}", 4, "no tiene un campo «y». Tiene: x"),
        ("struct P { int x; };\nint main() {\n    struct P p, *q = &p;\n    q.x = 1;\n}", 4, "usa «->»"),
        ("int main() {\n    char s[5];\n    s = \"hola\";\n}", 3, "strcpy"),
        ("#include <string.h>\nint main() {\n    char s[4];\n    strcpy(s, \"hola\");\n}", 4, "Te sales"),
        ("int main() {\n    char *s = \"hola\";\n    s[0] = 'H';\n}", 3, "no se pueden modificar"),
        ("int main() {\n    char *s = \"a\";\n    if (s == \"a\") return 1;\n}", 3, "strcmp"),
        ("int main() {\n    int x = 1;\n    if (x = 2) x = 3;\n    3 = x;\n}", 4, "no se puede modificar"),
        ("Nodo *p;\nint main() { return 0; }", 1, "No conozco el tipo «Nodo»"),
        ("int main() {\n    int x = 1;\n    else x = 2;\n}", 3, "«else» no tiene un «if»"),
        ("int main() {\n    return 0;\n}\n}", 4, "Sobra una llave"),
        ("int f(int x) { if (x) return 1; }\nint main() {\n    int y = f(0);\n    return y;\n}", 3, "sin devolver un valor"),
        ("int suma(int a) { return a; }", 1, "Falta la función main"),
        ("int main() {\n    for (int i = 0; i < 3; i++) break;\n    break;\n}", 3, "dentro de un ciclo"),
        ("void f() {}\nint main() {\n    int x = f();\n}", 3, "es void"),
        ("int main() {\n    int x = 5;\n    int *p = x;\n}", 3, "¿Falta un «&»?"),
        ("int main() {\n    int x = 08;\n}", 2, "no es un número"),
        ("int main() {\n    char c = 'ab';\n}", 2, "un solo carácter"),
        ("#include <stdlib.h>\nint main() {\n    int n = 3;\n    int *v = malloc(n);\n    v[0] = 1;\n}", 5, "Te sales de la memoria pedida en la línea 4"),
    ];

    #[test]
    fn errores_que_ensenan() {
        let mut bad = String::new();
        for (src, line, want) in WRONG {
            match play(src, "").1 {
                End::Error { msg, line: got, .. } if msg.contains(want) && got == *line => {}
                End::Error { class, msg, line: got } => {
                    bad += &format!("\n{src}\n  dio {got}: {class}: {msg}\n  quería {line}: {want}\n")
                }
                _ => bad += &format!("\nno dio error:\n{src}\n"),
            }
        }
        assert!(bad.is_empty(), "{bad}");
    }

    #[test]
    fn avisa_memoria_sin_liberar() {
        let src = "#include <stdlib.h>\nint main() { int *p = malloc(8); p = malloc(4); free(p); return 3; }";
        let End::Ok(3, Some(m)) = play(src, "").1 else { panic!() };
        assert!(m.contains("1 bloque") && m.contains("8 bytes"), "{m}");
    }

    #[test]
    fn el_return_conserva_las_variables() {
        let (io, _) = play("int main() {\n    int a = 2;\n    for (int i = 0; ; i++) { int b = 5; return a + b; }\n}", "");
        let s = io.batch.steps.iter().find(|s| s.event == crate::runner::trace::Event::Return).unwrap();
        let names: Vec<_> = io.batch.frames[*s.frames.last().unwrap()].vars.iter().map(|v| v.0.as_str()).collect();
        assert_eq!(names, ["a", "i", "b"]);
    }

    #[test]
    fn ciclos_infinitos() {
        for src in ["int main() { while (1); }", "int main() { for (;;) {} }", "int f(int n) { return n ? f(n - 1) : 0; }\nint main() { for (;;) f(3); }"] {
            assert!(matches!(play(src, "").1, End::Limit), "{src}");
        }
    }
}
