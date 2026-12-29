# Tutor_Algorithm

IDE de escritorio para aprender algoritmos en **Python** y **C**. Escribes el código y lo
ves como bloques, o armas los bloques y se escribe el código. Al ejecutarlo, avanzas o
retrocedes paso a paso y ves cambiar listas, matrices, grafos, árboles y punteros, con
la explicación de cada paso.

![Dijkstra en la vista Escena](docs/escena.png)

## Instalar

Descarga tu versión desde
[Releases](https://github.com/Nhigtus/Tutor_Algorithm/releases/latest):

- **Windows:** abre `tutor_algorithm-windows-x86_64.exe`. Si aparece un aviso de editor
  desconocido, es porque el programa no está firmado.
- **Linux:** `chmod +x tutor_algorithm-linux-x86_64` y ábrelo.

Para **C** no hace falta instalar nada: la app trae su propio intérprete. Para **Python**
necesitas Python 3.8 o superior.

Guarda el programa en una carpeta tuya: así podrá actualizarse solo. Al abrir, consulta en
GitHub si hay una versión nueva; solo la instala si pulsas *Actualizar*. Puedes desactivar
esa consulta en los ajustes.

## Usar

La **biblioteca** (Ctrl+L) trae 25 algoritmos listos. Si cambias entre Python y C con uno
abierto, verás el mismo algoritmo en el otro lenguaje.

![Árbol binario de búsqueda en C, en la vista Taller](docs/taller.png)

- **Taller:** bloques, código y datos.
- **Escena:** el dibujo en grande, para estudiar o exponer.
- **Línea de tiempo:** el relieve sube cuando el programa entra en una función o en un
  ciclo. Arrástrala para ir a cualquier momento.

| Tecla | Acción |
|---|---|
| F5 | Ejecutar |
| F6 | Cambiar entre Taller y Escena |
| F9 / F10 | Paso anterior / siguiente |
| F11 | Siguiente sin entrar en las funciones |
| Ctrl+L | Biblioteca |
| Ctrl+Z / Ctrl+Y | Deshacer / rehacer |
| Ctrl+S / Ctrl+O / Ctrl+N | Guardar / abrir / nuevo |

Con los bloques: **arrastra** desde *Agregar* o entre bloques, haz **clic en una expresión**
para cambiarla, **clic derecho** para más opciones y **suelta sobre la paleta** para borrar.

Significado de los colores en los datos: **relleno amarillo**, acaba de cambiar;
**borde azul**, la línea actual lo lee; **borde amarillo**, la línea actual lo escribe.
El `×12` junto a un bloque es cuántas veces se ha ejecutado.

Para que el dibujo reconozca mejor tus datos, usa nombres claros: `grafo` o `adyacencia`,
`visitado`, `cola`, `distancia`, `previo` o `padre`; `izq`/`der` o `siguiente` en nodos;
`monticulo` o `heap`; `tabla` o `hash`.

También se puede abrir desde la terminal:

    tutor_algorithm archivo.c --ejecutar     abrir y ejecutar
    tutor_algorithm archivo.py --escena      abrir con los dibujos en grande
    tutor_algorithm archivo.py --paso 40     abrir en un paso exacto

## Qué C entiende

Lo que se usa en un curso: funciones y recursión, punteros (también a funciones),
arreglos de una o más dimensiones y de largo variable, `struct`, `union`, `enum`,
`typedef`, `malloc`/`free`, `switch`, macros, `printf`/`scanf` y lo habitual de `stdlib.h`,
`string.h`, `math.h`, `ctype.h`, `limits.h`, `stdbool.h` y `stdint.h`.

Explica errores que un compilador normal deja pasar: salirse de un arreglo, usar una
variable sin valor, un puntero nulo o memoria ya liberada, y avisa si faltó un `free`.

No están disponibles `goto`, los campos de bits, los archivos (`fopen`) ni dividir el
programa en varios archivos.

## Límites

Se detiene a los 20 000 pasos para frenar ciclos infinitos: usa casos pequeños.

El código Python se ejecuta con tus permisos, igual que con `python archivo.py`: abre solo
algoritmos en los que confíes. El código C corre dentro de la app y no toca tu computador.

Para usar otro Python: variable de entorno `TUTOR_PYTHON`.

## Compilar

Con [Rust](https://rustup.rs) y un compilador de C instalados:

    cargo run --release      compilar y abrir
    cargo test               pruebas (necesitan Python)

En Debian hace falta `build-essential`. Si la ventana no abre, instala
`libxkbcommon-x11-0` y `libgl1`.

GitHub compila y prueba cada cambio en Windows y Linux. Para modificar la app o publicar
una versión, empieza por [docs/ARQUITECTURA.md](docs/ARQUITECTURA.md).

Tipografías: Instrument Sans y JetBrains Mono, con licencia SIL OFL (en `recursos/`).
