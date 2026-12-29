// Tabla hash: las claves que chocan comparten una lista enlazada.
#include <stdio.h>
#include <stdlib.h>
#define TAM 5

typedef struct Entrada {
    int clave;
    struct Entrada *siguiente;
} Entrada;

Entrada *tabla[TAM];

void insertar(int clave) {
    int casilla = clave % TAM;
    Entrada *nueva = malloc(sizeof(Entrada));
    nueva->clave = clave;
    nueva->siguiente = tabla[casilla];
    tabla[casilla] = nueva;
}

int buscar(int clave) {
    int pasos = 0;
    Entrada *actual = tabla[clave % TAM];
    while (actual != NULL) {
        pasos++;
        if (actual->clave == clave) {
            return pasos;
        }
        actual = actual->siguiente;
    }
    return -1;
}

void llenar(int claves[], int n) {
    for (int i = 0; i < n; i++) {
        insertar(claves[i]);
    }
}

int main(void) {
    int claves[] = {12, 7, 22, 5, 3};
    llenar(claves, 5);
    printf("12 aparece en %d pasos\n", buscar(12));
    for (int i = 0; i < TAM; i++) {
        while (tabla[i] != NULL) {
            Entrada *siguiente = tabla[i]->siguiente;
            free(tabla[i]);
            tabla[i] = siguiente;
        }
    }
    return 0;
}
