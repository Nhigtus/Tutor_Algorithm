// Mochila 0/1 con programación dinámica.
#include <stdio.h>
#define N 4
#define CAPACIDAD 7

int mochila(int pesos[], int valores[]) {
    int tabla[N + 1][CAPACIDAD + 1] = {0};
    for (int i = 1; i <= N; i++) {
        for (int w = 0; w <= CAPACIDAD; w++) {
            tabla[i][w] = tabla[i - 1][w];
            if (pesos[i - 1] <= w) {
                int con_objeto = valores[i - 1] + tabla[i - 1][w - pesos[i - 1]];
                if (con_objeto > tabla[i][w]) {
                    tabla[i][w] = con_objeto;
                }
            }
        }
    }
    return tabla[N][CAPACIDAD];
}

int main(void) {
    int pesos[N] = {1, 3, 4, 5};
    int valores[N] = {1, 4, 5, 7};
    printf("Valor maximo: %d\n", mochila(pesos, valores));
    return 0;
}
