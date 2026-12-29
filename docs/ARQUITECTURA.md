# Arquitectura

    texto Python ──► doc/ ──► bloques y pistas ──► views/blocks.rs
         │
         └──► runner/ ──► Python + motor.py ──► traza ──► views/data.rs ──► viz/

| Carpeta | Responsabilidad |
|---|---|
| `src/doc` | Convierte el texto en bloques (`blocks.rs`) y calcula qué casillas usa cada línea (`hints.rs`) |
| `src/runner` | Lanza Python, recibe los pasos y explica errores. `motor.py` va dentro del ejecutable |
| `src/viz` | Dibujos de datos, uno por archivo |
| `src/views` | Paneles de la ventana |
| `src/theme.rs` | Todos los colores |
| `src/app.rs` | Une todo |

## Reglas que conviene mantener

1. **El texto es el original.** Los bloques se calculan a partir de él. Cada bloque y
   expresión guarda su rango de bytes; la edición visual cambiará solo ese trozo.
2. **Nada se pierde.** El código sin bloque propio sale como bloque genérico, y si está
   incompleto se ven los últimos bloques válidos.
3. **Primero se graba, luego se reproduce.** La ejecución produce una traza completa;
   por eso se puede retroceder. Un dibujo nuevo nunca necesita tocar el motor.
4. **La app no ejecuta expresiones del usuario.** `hints.rs` solo calcula índices simples.

## Agregar cosas

**Un dibujo** (árbol, montículo, conjuntos disjuntos…): crea `src/viz/mio.rs`,
implementa `Visualizer` y súmalo a `registry()` en `viz/mod.rs`.

- `score`: 0 si no sirve para ese valor; gana el mayor. Hoy: grafo 90, matriz 80,
  barras 60, casillas y tabla 40, texto 1. Desde 80 se muestra arriba.
- `draw`: recibe `VarView`, con el valor actual, el anterior y los accesos de la línea.

Los objetos de clases propias llegan como `Value::Obj` con su `id` y sus campos ya
anidados: es lo necesario para dibujar árboles y listas enlazadas.

**Un ejemplo**: guarda el `.py` en `ejemplos/` y agrega una línea en `src/examples.rs`.
Las pruebas lo ejecutan solas.

**Un bloque**: agrega un caso en `Builder::statement` (`doc/blocks.rs`). El nombre del
nodo es el de la gramática tree-sitter-python.

**Un tema**: desde la app, *Apariencia → Crear mi propio tema*. Queda como `.json` en
`~/.config/trazo/temas` o `%APPDATA%\trazo\temas`.

**El nombre de la app**: la constante `NAME` en `app.rs`.

## Pendiente

- [ ] Etapa 3: crear, arrastrar y editar bloques
- [ ] Etapa 4: árbol de recursión, árboles binarios, listas enlazadas y montículos
- [ ] Ideas: comparar dos algoritmos, gráfica de crecimiento de pasos según n
