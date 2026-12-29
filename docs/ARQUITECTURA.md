# Arquitectura

    texto Python ──► doc/ ──► bloques y pistas ──► views/blocks.rs
         ▲                                              │ Action
         └──────────────── doc/edit.rs ◄────────────────┘
         │
         └──► runner/ ──► Python + motor.py ──► traza ──► views/data.rs ──► viz/

| Carpeta | Responsabilidad |
|---|---|
| `src/doc` | Convierte el texto en bloques (`blocks.rs`) y calcula qué casillas usa cada línea (`hints.rs`) |
| `src/doc/edit.rs` | Mover, crear, borrar y editar bloques, como cambios en el texto |
| `src/runner` | Lanza Python, recibe los pasos y explica errores. `motor.py` va dentro del ejecutable |
| `src/runner/calls.rs` | Árbol de llamadas recursivas, a partir de la traza |
| `src/narrate.rs` | La explicación en español de cada paso |
| `src/viz` | Dibujos de datos, uno por archivo |
| `src/views` | Paneles de la ventana |
| `src/theme.rs` | Todos los colores |
| `src/history.rs` | Deshacer y rehacer |
| `src/update.rs` | Actualizaciones desde GitHub |
| `src/app.rs` | Une todo |

## Reglas que conviene mantener

1. **El texto es el original.** Los bloques se calculan a partir de él. Cada bloque y
   expresión guarda su rango de bytes; `edit.rs` cambia solo ese trozo y rechaza todo
   cambio que deje Python inválido.
2. **Nada se pierde.** El código sin bloque propio sale como bloque genérico, y si está
   incompleto se ven los últimos bloques válidos.
3. **Primero se graba, luego se reproduce.** La ejecución produce una traza completa;
   por eso se puede retroceder. Un dibujo nuevo nunca necesita tocar el motor.
4. **La app no ejecuta expresiones del usuario.** `hints.rs` solo calcula índices simples.

## Agregar cosas

**Un dibujo** (conjuntos disjuntos, tabla hash…): crea `src/viz/mio.rs`,
implementa `Visualizer` y súmalo a `registry()` en `viz/mod.rs`.

- `score`: 0 si no sirve para ese valor; gana el mayor. Hoy: grafo y nodos 90, montículo 85,
  matriz 80, barras 60, casillas y tabla 40, texto 1. Desde 80 se muestra arriba.
- Animación: `VarView::t` va de 0 a 1 en cada paso. Dibuja lo intermedio entre `before` y
  `value`; no hace falta guardar nada.
- `draw`: recibe `VarView`, con el valor actual, el anterior y los accesos de la línea.

Los objetos de clases propias llegan como `Value::Obj` con su `id` y sus campos ya
anidados: es lo necesario para dibujar árboles y listas enlazadas.

**Un ejemplo**: guarda el `.py` en `ejemplos/` y agrega una línea en `src/examples.rs`.
Las pruebas lo ejecutan solas.

**Un bloque para crear**: una línea en `src/doc/palette.rs`.

**Cómo se ve una instrucción**: agrega un caso en `Builder::statement` (`doc/blocks.rs`). El nombre del
nodo es el de la gramática tree-sitter-python.

**Un tema**: desde la app, *Apariencia → Crear mi propio tema*. Queda como `.json` en
`~/.config/tutor_algorithm/temas` o `%APPDATA%\tutor_algorithm\temas`.

**El nombre de la app**: la constante `NAME` en `app.rs`.

## Publicar una versión

1. Sube el número en `Cargo.toml` y ejecuta `cargo check` para actualizar `Cargo.lock`.
2. Escribe qué cambió en `CAMBIOS.md`, bajo `## X.Y.Z`.
3. Sube los cambios a `main` y espera a que *Actions* termine en verde.
4. En GitHub: *Actions → Compilar → Run workflow*, marca **Publicar** y confirma.
   Si ese número ya se publicó, el paso falla y no cambia nada.

GitHub compila, prueba y publica. Las apps instaladas lo detectan al abrirse, comprueban
el SHA-256 y se reemplazan. Si cambias el nombre de los archivos publicados, las apps
anteriores dejarán de encontrar la actualización.

Quien pueda publicar versiones en el repositorio puede llegar a todos los equipos con la
app: protege esa cuenta con verificación en dos pasos.

## Pendiente

- [ ] Ideas: comparar dos algoritmos, gráfica de crecimiento de pasos según n
