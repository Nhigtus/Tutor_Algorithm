// Merge sort: divide y vencerás.
#include <stdio.h>

void mezclar(int lista[], int inicio, int mitad, int fin) {
    int temporal[fin - inicio + 1];
    int i = inicio, j = mitad + 1, k = 0;
    while (i <= mitad && j <= fin) {
        if (lista[i] <= lista[j]) {
            temporal[k++] = lista[i++];
        } else {
            temporal[k++] = lista[j++];
        }
    }
    while (i <= mitad) {
        temporal[k++] = lista[i++];
    }
    while (j <= fin) {
        temporal[k++] = lista[j++];
    }
    for (k = 0; k <= fin - inicio; k++) {
        lista[inicio + k] = temporal[k];
    }
}

void merge_sort(int lista[], int inicio, int fin) {
    if (inicio < fin) {
        int mitad = (inicio + fin) / 2;
        merge_sort(lista, inicio, mitad);
        merge_sort(lista, mitad + 1, fin);
        mezclar(lista, inicio, mitad, fin);
    }
}

int main(void) {
    int lista[] = {38, 27, 43, 3, 9, 82, 10, 19};
    int n = sizeof(lista) / sizeof(lista[0]);
    merge_sort(lista, 0, n - 1);
    for (int i = 0; i < n; i++) {
        printf("%d ", lista[i]);
    }
    printf("\n");
    return 0;
}
