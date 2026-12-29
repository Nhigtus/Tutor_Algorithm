// Heapsort: ordenar con un montículo guardado en un arreglo.
#include <stdio.h>

void hundir(int monticulo[], int i, int n) {
    while (2 * i + 1 < n) {
        int mayor = i;
        int izq = 2 * i + 1;
        int der = 2 * i + 2;
        if (monticulo[izq] > monticulo[mayor]) {
            mayor = izq;
        }
        if (der < n && monticulo[der] > monticulo[mayor]) {
            mayor = der;
        }
        if (mayor == i) {
            return;
        }
        int t = monticulo[i];
        monticulo[i] = monticulo[mayor];
        monticulo[mayor] = t;
        i = mayor;
    }
}

void heapsort(int monticulo[], int n) {
    for (int i = n / 2 - 1; i >= 0; i--) {
        hundir(monticulo, i, n);
    }
    for (int fin = n - 1; fin > 0; fin--) {
        int t = monticulo[0];
        monticulo[0] = monticulo[fin];
        monticulo[fin] = t;
        hundir(monticulo, 0, fin);
    }
}

int main(void) {
    int monticulo[] = {4, 10, 3, 5, 1, 8};
    heapsort(monticulo, 6);
    for (int i = 0; i < 6; i++) {
        printf("%d ", monticulo[i]);
    }
    printf("\n");
    return 0;
}
