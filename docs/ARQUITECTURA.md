# Arquitectura

    texto ──► doc/ ──► bloques y pistas ──► views/blocks.rs
      ▲                                         │ Action
      └──────────── doc/edit.rs ◄───────────────┘
      │
      └──► Python: runner/motor.py ─┐
           C:      src/c/          ─┴─► traza ──► narrate.rs, views/data.rs ──► viz/
                                          │
                                          └──► lab/ ──► curvas y carreras (app/lab.rs)

Los dos lenguajes producen **la misma traza**. Por eso un dibujo, la línea de tiempo o el
árbol de llamadas se escriben una vez y sirven para ambos.

| Carpeta | Responsabilidad |
|---|---|
| `src/lang.rs` | Los lenguajes: extensión, archivo inicial, comentarios |
| `src/doc` | Convierte el texto en bloques (`blocks.rs` para Python, `c.rs` para C) y calcula qué casillas usa cada línea (`hints.rs`) |
| `src/doc/edit.rs` | Mover, crear, borrar y editar bloques, como cambios en el texto |
| `src/c` | Intérprete de C: `lex` → `parse` → `exec`, con `memory` y `library` |
| `src/runner` | Lanza la ejecución, recibe los pasos y explica errores. `motor.py` va dentro del ejecutable |
| `src/runner/calls.rs` | Árbol de llamadas recursivas, a partir de la traza |
| `src/narrate.rs` | La explicación en español de cada paso |
| `src/lab` | Medir y comparar: `gen.rs` fabrica los datos, `contar.py` cuenta líneas y `fit.rs` reconoce la curva |
| `src/viz` | Dibujos de datos, uno por archivo |
| `src/views` | Paneles. `kit.rs` tiene las piezas comunes, `player.rs` la línea de tiempo, `chart.rs` las curvas y `memory.rs` la memoria de C |
| `src/app.rs`, `src/app/layout.rs`, `src/app/lab.rs` | La lógica de la ventana, su aspecto, y las vistas Medir y Comparar |
| `src/theme.rs` | Todos los colores y las tipografías |
| `src/history.rs`, `src/update.rs` | Deshacer, y actualizaciones desde GitHub |

## Reglas que conviene mantener

1. **El texto es el original.** Los bloques se calculan a partir de él. Cada bloque y
   expresión guarda su rango de bytes; `edit.rs` cambia solo ese trozo y rechaza todo
   cambio que deje el código inválido.
2. **Nada se pierde.** El código sin bloque propio sale como bloque genérico, y si está
   incompleto se ven los últimos bloques válidos.
3. **Primero se graba, luego se reproduce.** La ejecución produce una traza completa;
   por eso se puede retroceder. Un dibujo nuevo nunca necesita tocar los motores.
4. **La app no ejecuta expresiones del usuario.** `hints.rs` solo calcula índices simples.
5. **Medir es contar líneas, no segundos.** Así el resultado es el mismo en cualquier
   computador. Los datos al azar usan siempre la misma semilla.
6. **C se comporta como gcc en 64 bits**, salvo que un error se explica en vez de seguir
   con basura.

## Agregar cosas

**Un dibujo** (árboles B, tries…): crea `src/viz/mio.rs`, implementa
`Visualizer` y súmalo a `registry()` en `viz/mod.rs`.

- `score`: 0 si no sirve para ese valor; gana el mayor. Hoy: grafo y nodos 90, tabla hash
  88, montículo 85, conjuntos 84, matriz 80, barras 60, casillas y tabla 40, texto 1. Desde 80 ocupa el
  centro de la vista Ver.
- Animación: `VarView::t` va de 0 a 1 en cada paso. Dibuja lo intermedio entre `before` y
  `value`; no hace falta guardar nada.
- `draw`: recibe `VarView`, con el valor actual, el anterior y los accesos de la línea.

Los objetos de clases y las estructuras de C llegan como `Value::Obj`, con su `id` y sus
campos ya anidados.

**Un ejemplo**: guarda el archivo en `ejemplos/` y agrega una línea en `src/examples.rs`.
Las pruebas lo ejecutan solas. Con el mismo nombre en Python y en C, la app los empareja.

**Una función de C**: declárala en `src/c/headers.rs`, con C de verdad, y escribe lo que
hace en `src/c/library.rs`.

**Una prueba de C**: deja `nombre.c` en `pruebas/c`, y la salida que da gcc en `nombre.txt`
(si lee datos, van en `nombre.in`):

    gcc nombre.c -o p -lm && ./p > nombre.txt

**Un bloque para crear**: una línea en `src/doc/palette.rs`.

**Cómo se ve una instrucción**: agrega un caso en `Builder::statement`, en
`doc/blocks.rs` o `doc/c.rs`. El nombre del nodo es el de la gramática de tree-sitter.

**Una pareja para comparar**: una línea en `PAIRS`, en `src/app/lab.rs`.

**Una clase de datos para medir**: un caso en `Kind`, en `src/lab/gen.rs`. `read` la reconoce
en la llamada del usuario y `write` la fabrica para cualquier tamaño.

**Un tema**: desde la app, *Ajustes → Crear mi tema*. Queda como `.json` en
`~/.config/tutor_algorithm/temas` o `%APPDATA%\tutor_algorithm\temas`.

**Otro lenguaje**: agrégalo a `Lang`, escribe su constructor de bloques en `doc/` y un
motor que produzca la misma traza. El resto de la app no cambia.

## Publicar una versión

1. Sube el número en `Cargo.toml` y ejecuta `cargo check` para actualizar `Cargo.lock`.
2. Escribe qué cambió en `CAMBIOS.md`, bajo `## X.Y.Z`.
3. Sube los cambios a `main` y espera a que *Actions* termine en verde.
4. En GitHub: *Actions → Publicar versión → Run workflow*.
   Si ese número ya se publicó, se detiene y no cambia nada.

Cada cambio en `main` también abre la ventana en Windows y en Linux: las fotos quedan al pie
de esa ejecución de *Compilar*, en *Artifacts*.

GitHub compila, prueba y publica. Las apps instaladas lo detectan al abrirse, comprueban
el SHA-256 y se reemplazan. Si cambias el nombre de los archivos publicados, las apps
anteriores dejarán de encontrar la actualización.

Quien pueda publicar versiones en el repositorio puede llegar a todos los equipos con la
app: protege esa cuenta con verificación en dos pasos.
