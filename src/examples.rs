//! Ejemplos incluidos. Para agregar uno: crea el .py en `ejemplos/` y una línea aquí.

pub struct Example {
    pub group: &'static str,
    pub name: &'static str,
    pub source: &'static str,
}

macro_rules! ejemplos {
    ($($group:literal, $name:literal, $file:literal;)*) => {
        &[$(Example { group: $group, name: $name,
            source: include_str!(concat!("../ejemplos/", $file)) }),*]
    };
}

pub const ALL: &[Example] = ejemplos! {
    "Programación dinámica", "Mochila 0/1", "mochila.py";
    "Programación dinámica", "Subsecuencia común (LCS)", "subsecuencia.py";
    "Programación dinámica", "Fibonacci con memoria", "fibonacci.py";
    "Divide y vencerás", "Merge sort", "mergesort.py";
    "Divide y vencerás", "Quicksort", "quicksort.py";
    "Divide y vencerás", "Torres de Hanoi", "hanoi.py";
    "Backtracking", "N reinas", "reinas.py";
    "Voraces", "Selección de actividades", "actividades.py";
    "Grafos", "Dijkstra", "dijkstra.py";
    "Grafos", "Recorrido en anchura (BFS)", "anchura.py";
    "Estructuras", "Árbol binario de búsqueda", "arbol_busqueda.py";
    "Estructuras", "Invertir lista enlazada", "lista_enlazada.py";
    "Estructuras", "Heapsort", "heapsort.py";
};
