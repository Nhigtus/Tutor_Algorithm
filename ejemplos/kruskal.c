// Kruskal: el árbol más barato que une todo el grafo, con conjuntos disjuntos.
// padre[x] dice de quién cuelga x. Quien es su propio padre representa al conjunto.
#include <stdio.h>
#include <stdlib.h>

typedef struct {
    int a;
    int b;
    int peso;
} Arista;

int comparar(const void *x, const void *y) {
    return ((const Arista *)x)->peso - ((const Arista *)y)->peso;
}

int buscar(int padre[], int x) {
    while (padre[x] != x) {
        padre[x] = padre[padre[x]]; // acorta el camino
        x = padre[x];
    }
    return x;
}

int kruskal(Arista aristas[], int m, int n) {
    int padre[n];
    Arista arbol[n];
    int elegidas = 0, costo = 0;
    for (int i = 0; i < n; i++) {
        padre[i] = i;
    }
    qsort(aristas, m, sizeof(Arista), comparar);
    for (int i = 0; i < m; i++) {
        int raiz_a = buscar(padre, aristas[i].a);
        int raiz_b = buscar(padre, aristas[i].b);
        if (raiz_a != raiz_b) { // unirlas no forma un ciclo
            padre[raiz_a] = raiz_b;
            arbol[elegidas++] = aristas[i];
            costo += aristas[i].peso;
        }
    }
    for (int i = 0; i < elegidas; i++) {
        printf("%d-%d ", arbol[i].a, arbol[i].b);
    }
    return costo;
}

int main(void) {
    Arista aristas[] = {{0, 1, 4}, {0, 2, 3}, {1, 2, 1}, {1, 3, 2}, {2, 3, 4}, {3, 4, 2}, {4, 5, 6}, {3, 5, 7}};
    int costo = kruskal(aristas, 8, 6);
    printf("\nCosto total: %d\n", costo);
    return 0;
}
