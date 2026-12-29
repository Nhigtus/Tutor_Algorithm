// Ordenamiento por inserción: cada número se corre hasta su lugar.
#include <stdio.h>

void insercion(int lista[], int n) {
    for (int i = 1; i < n; i++) {
        int actual = lista[i];
        int j = i;
        while (j > 0 && lista[j - 1] > actual) {
            lista[j] = lista[j - 1];
            j--;
        }
        lista[j] = actual;
    }
}

int main(void) {
    int numeros[] = {7, 2, 9, 4, 1, 8, 3, 6};
    insercion(numeros, 8);
    for (int i = 0; i < 8; i++) {
        printf("%d ", numeros[i]);
    }
    printf("\n");
    return 0;
}
