//! Biblioteca de algoritmos. Para agregar uno: crea el archivo en `ejemplos/`
//! y una línea aquí. Las pruebas lo ejecutan solas.

use crate::lang::Lang;

pub struct Example {
    pub lang: Lang,
    pub group: &'static str,
    pub name: &'static str,
    /// Cuánto crece el trabajo con el tamaño de los datos.
    pub cost: &'static str,
    pub source: &'static str,
}

macro_rules! ejemplos {
    ($($lang:ident $file:literal $name:literal $cost:literal $group:literal;)*) => {
        &[$(Example { lang: Lang::$lang, group: $group, name: $name, cost: $cost,
            source: include_str!(concat!("../ejemplos/", $file)) }),*]
    };
}

pub const ALL: &[Example] = ejemplos! {
    Python "insercion.py"      "Inserción"                  "O(n²)"       "Ordenar y buscar";
    Python "busqueda_lineal.py"  "Búsqueda lineal"          "O(n)"        "Ordenar y buscar";
    Python "busqueda_binaria.py" "Búsqueda binaria"         "O(log n)"    "Ordenar y buscar";
    Python "quicksort.py"      "Quicksort"                  "O(n log n)"  "Divide y vencerás";
    Python "mergesort.py"      "Merge sort"                 "O(n log n)"  "Divide y vencerás";
    Python "hanoi.py"          "Torres de Hanoi"            "O(2^n)"       "Divide y vencerás";
    Python "mochila.py"        "Mochila 0/1"                "O(n·W)"      "Programación dinámica";
    Python "subsecuencia.py"   "Subsecuencia común (LCS)"   "O(n·m)"      "Programación dinámica";
    Python "fibonacci_simple.py" "Fibonacci sin memoria"    "O(1.6^n)"    "Programación dinámica";
    Python "fibonacci.py"      "Fibonacci con memoria"      "O(n)"        "Programación dinámica";
    Python "dijkstra.py"       "Dijkstra"                   "O(E log V)"  "Grafos";
    Python "anchura.py"        "Recorrido en anchura (BFS)" "O(V + E)"    "Grafos";
    Python "kruskal.py"        "Kruskal"                    "O(E log E)"  "Grafos";
    Python "reinas.py"         "N reinas"                   "O(n!)"       "Backtracking";
    Python "actividades.py"    "Selección de actividades"   "O(n log n)"  "Voraces";
    Python "arbol_busqueda.py" "Árbol de búsqueda"          "O(log n)"    "Estructuras";
    Python "avl.py"            "Árbol AVL"                  "O(log n)"    "Estructuras";
    Python "lista_enlazada.py" "Invertir lista enlazada"    "O(n)"        "Estructuras";
    Python "heapsort.py"       "Heapsort"                   "O(n log n)"  "Estructuras";
    C "insercion.c"            "Inserción"                  "O(n²)"       "Ordenar y buscar";
    C "busqueda_lineal.c"      "Búsqueda lineal"            "O(n)"        "Ordenar y buscar";
    C "busqueda_binaria.c"     "Búsqueda binaria"           "O(log n)"    "Ordenar y buscar";
    C "quicksort.c"            "Quicksort"                  "O(n log n)"  "Divide y vencerás";
    C "mergesort.c"            "Merge sort"                 "O(n log n)"  "Divide y vencerás";
    C "hanoi.c"                "Torres de Hanoi"            "O(2^n)"       "Divide y vencerás";
    C "fibonacci_simple.c"     "Fibonacci sin memoria"      "O(1.6^n)"    "Programación dinámica";
    C "mochila.c"              "Mochila 0/1"                "O(n·W)"      "Programación dinámica";
    C "dijkstra.c"             "Dijkstra"                   "O(V²)"       "Grafos";
    C "anchura.c"              "Recorrido en anchura (BFS)" "O(V²)"       "Grafos";
    C "kruskal.c"              "Kruskal"                    "O(E log E)"  "Grafos";
    C "reinas.c"               "N reinas"                   "O(n!)"       "Backtracking";
    C "actividades.c"          "Selección de actividades"   "O(n log n)"  "Voraces";
    C "arbol_busqueda.c"       "Árbol de búsqueda"          "O(log n)"    "Estructuras";
    C "avl.c"                  "Árbol AVL"                  "O(log n)"    "Estructuras";
    C "lista_enlazada.c"       "Invertir lista enlazada"    "O(n)"        "Estructuras";
    C "heapsort.c"             "Heapsort"                   "O(n log n)"  "Estructuras";
    C "arreglo_dinamico.c"     "Arreglo dinámico"           "O(1)"        "Estructuras";
    C "tabla_hash.c"           "Tabla hash"                 "O(1)"        "Estructuras";
};
