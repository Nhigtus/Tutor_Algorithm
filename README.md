# Trazo

IDE de escritorio para aprender algoritmos en Python. Escribes el código y lo ves
como bloques; al ejecutarlo, avanzas o retrocedes paso a paso y ves cambiar listas,
matrices, grafos y llamadas recursivas.

## Usar

Necesita Python 3.8 o superior instalado.

    ./trazo                                  abrir
    ./trazo archivo.py --ejecutar            abrir y ejecutar
    ./trazo archivo.py --paso 40             abrir en un paso exacto (útil para exponer)

| Tecla | Acción |
|---|---|
| F5 | Ejecutar |
| F9 / F10 | Paso anterior / siguiente |
| F11 | Siguiente sin entrar en las funciones |
| Ctrl+S / Ctrl+O / Ctrl+N | Guardar / abrir / nuevo |

Significado de los colores en los datos: **relleno amarillo**, acaba de cambiar;
**borde azul**, la línea actual lo lee; **borde amarillo**, la línea actual lo escribe.
El `×12` junto a un bloque es cuántas veces se ha ejecutado.

Se detiene a los 20 000 pasos para frenar ciclos infinitos.
Para usar otro Python: variable de entorno `TRAZO_PYTHON`.

El código se ejecuta con tus permisos, igual que con `python archivo.py`:
abre solo algoritmos en los que confíes.

## Compilar

Con [Rust](https://rustup.rs) instalado:

    cargo run --release      compilar y abrir
    cargo test               pruebas (necesitan Python)

En Debian hace falta `build-essential`. Si la ventana no abre, instala
`libxkbcommon-x11-0` y `libgl1`.

**Windows:** al subir este proyecto a GitHub, la pestaña *Actions* compila las
versiones de Windows y Linux y las deja para descargar.

Para modificarlo, empieza por `docs/ARQUITECTURA.md`.
