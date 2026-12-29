// N reinas con backtracking: probar, avanzar y deshacer.
#include <stdio.h>
#include <stdlib.h>
#include <stdbool.h>
#define N 5

char tablero[N][N];
int columna[N];

bool es_segura(int fila, int col) {
    for (int f = 0; f < fila; f++) {
        if (columna[f] == col || abs(columna[f] - col) == fila - f) {
            return false;
        }
    }
    return true;
}

bool resolver(int fila) {
    if (fila == N) {
        return true;
    }
    for (int col = 0; col < N; col++) {
        if (es_segura(fila, col)) {
            columna[fila] = col;
            tablero[fila][col] = 'R';
            if (resolver(fila + 1)) {
                return true;
            }
            tablero[fila][col] = '.'; // deshacer
        }
    }
    return false;
}

int main(void) {
    for (int f = 0; f < N; f++) {
        for (int c = 0; c < N; c++) {
            tablero[f][c] = '.';
        }
    }
    if (resolver(0)) {
        for (int f = 0; f < N; f++) {
            printf("Fila %d: columna %d\n", f, columna[f]);
        }
    }
    return 0;
}
