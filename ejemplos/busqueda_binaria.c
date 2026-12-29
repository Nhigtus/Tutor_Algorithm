// Búsqueda binaria: en un arreglo ordenado, cada pregunta descarta la mitad.
#include <stdio.h>

int buscar(int lista[], int n, int objetivo) {
    int inicio = 0, fin = n - 1;
    while (inicio <= fin) {
        int mitad = (inicio + fin) / 2;
        if (lista[mitad] == objetivo) {
            return mitad;
        }
        if (lista[mitad] < objetivo) {
            inicio = mitad + 1;
        } else {
            fin = mitad - 1;
        }
    }
    return -1;
}

int main(void) {
    int numeros[] = {2, 5, 8, 12, 16, 23, 38, 56, 72, 91};
    printf("Está en la posición %d\n", buscar(numeros, 10, 72));
    return 0;
}
