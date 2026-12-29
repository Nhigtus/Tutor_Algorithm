// Selección de actividades: siempre se elige la que termina primero.
#include <stdio.h>
#include <stdlib.h>

typedef struct {
    int inicio;
    int fin;
} Actividad;

int comparar(const void *a, const void *b) {
    const Actividad *x = a;
    const Actividad *y = b;
    return x->fin - y->fin;
}

int main(void) {
    Actividad lista[] = {{3, 9}, {1, 4}, {5, 7}, {0, 6}, {8, 11}};
    int n = 5, fin_actual = 0, elegidas = 0;
    qsort(lista, n, sizeof(Actividad), comparar);
    for (int i = 0; i < n; i++) {
        if (lista[i].inicio >= fin_actual) {
            printf("De %d a %d\n", lista[i].inicio, lista[i].fin);
            fin_actual = lista[i].fin;
            elegidas++;
        }
    }
    printf("Elegidas: %d\n", elegidas);
    return 0;
}
