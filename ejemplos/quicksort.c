// Quicksort: intercambia por medio de punteros.
#include <stdio.h>

void intercambiar(int *a, int *b) {
    int t = *a;
    *a = *b;
    *b = t;
}

int particion(int lista[], int inicio, int fin) {
    int pivote = lista[fin];
    int i = inicio;
    for (int j = inicio; j < fin; j++) {
        if (lista[j] < pivote) {
            intercambiar(&lista[i], &lista[j]);
            i++;
        }
    }
    intercambiar(&lista[i], &lista[fin]);
    return i;
}

void quicksort(int lista[], int inicio, int fin) {
    if (inicio < fin) {
        int p = particion(lista, inicio, fin);
        quicksort(lista, inicio, p - 1);
        quicksort(lista, p + 1, fin);
    }
}

int main(void) {
    int numeros[] = {7, 2, 9, 4, 1, 8, 3, 6};
    quicksort(numeros, 0, 7);
    for (int i = 0; i < 8; i++) {
        printf("%d ", numeros[i]);
    }
    printf("\n");
    return 0;
}
