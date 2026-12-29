// Búsqueda lineal: mirar uno por uno hasta encontrarlo.
#include <stdio.h>

int buscar(int lista[], int n, int objetivo) {
    for (int i = 0; i < n; i++) {
        if (lista[i] == objetivo) {
            return i;
        }
    }
    return -1;
}

int main(void) {
    int numeros[] = {2, 5, 8, 12, 16, 23, 38, 56, 72, 91};
    printf("Está en la posición %d\n", buscar(numeros, 10, 72));
    return 0;
}
