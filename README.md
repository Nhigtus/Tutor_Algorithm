# Tutor_Algorithm

IDE de escritorio para aprender algoritmos en Python. Escribes el código y lo ves
como bloques, o armas los bloques y se escribe el código; al ejecutarlo, avanzas o retrocedes paso a paso y ves cambiar listas,
matrices, grafos y llamadas recursivas.

## Instalar

Necesita Python 3.8 o superior. Descarga tu versión desde
[Releases](https://github.com/Nhigtus/Tutor_Algorithm/releases/latest):

- **Windows:** abre `tutor_algorithm-windows-x86_64.exe`. Si aparece un aviso de editor
  desconocido, es porque el programa no está firmado.
- **Linux:** `chmod +x tutor_algorithm-linux-x86_64` y ábrelo.

Guárdalo en una carpeta tuya: así la app podrá actualizarse sola. Al abrir, consulta en
GitHub si hay una versión nueva; solo la instala si pulsas *Actualizar*. Puedes
desactivar esa consulta en *Ayuda*.

## Usar

    ./tutor_algorithm                                  abrir
    ./tutor_algorithm archivo.py --ejecutar            abrir y ejecutar
    ./tutor_algorithm archivo.py --escena    abrir con los dibujos en grande
    ./tutor_algorithm archivo.py --paso 40             abrir en un paso exacto (útil para exponer)

| Tecla | Acción |
|---|---|
| F5 | Ejecutar |
| F6 | Vista «Escena»: dibujos en grande |
| F9 / F10 | Paso anterior / siguiente |
| F11 | Siguiente sin entrar en las funciones |
| Ctrl+Z / Ctrl+Y | Deshacer / rehacer |
| Ctrl+S / Ctrl+O / Ctrl+N | Guardar / abrir / nuevo |

Con los bloques: **arrastra** desde *Crear* o entre bloques, haz **clic en una expresión**
para cambiarla, **clic derecho** para más opciones y **suelta sobre la paleta** para borrar.
Un clic en la paleta agrega el bloque después de la línea del cursor.

Para que el dibujo reconozca mejor tus datos, usa nombres claros: `visitados`, `cola`,
`previo` o `padre` en grafos; `izq`/`der` o `siguiente` en nodos; `monticulo` o `heap`.

Significado de los colores en los datos: **relleno amarillo**, acaba de cambiar;
**borde azul**, la línea actual lo lee; **borde amarillo**, la línea actual lo escribe.
El `×12` junto a un bloque es cuántas veces se ha ejecutado.

Se detiene a los 20 000 pasos para frenar ciclos infinitos.
Para usar otro Python: variable de entorno `TUTOR_PYTHON`.

El código se ejecuta con tus permisos, igual que con `python archivo.py`:
abre solo algoritmos en los que confíes.

## Compilar

Con [Rust](https://rustup.rs) instalado:

    cargo run --release      compilar y abrir
    cargo test               pruebas (necesitan Python)

En Debian hace falta `build-essential`. Si la ventana no abre, instala
`libxkbcommon-x11-0` y `libgl1`.

GitHub compila y prueba cada cambio en Windows y Linux. Cómo publicar una versión nueva:
`docs/ARQUITECTURA.md`.

Para modificarlo, empieza por `docs/ARQUITECTURA.md`.
