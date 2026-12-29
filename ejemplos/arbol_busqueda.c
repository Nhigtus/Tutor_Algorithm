// Árbol binario de búsqueda: insertar, recorrer y liberar la memoria.
#include <stdio.h>
#include <stdlib.h>

typedef struct Nodo {
    int valor;
    struct Nodo *izq;
    struct Nodo *der;
} Nodo;

Nodo *crear(int valor) {
    Nodo *nuevo = malloc(sizeof(Nodo));
    nuevo->valor = valor;
    nuevo->izq = NULL;
    nuevo->der = NULL;
    return nuevo;
}

Nodo *insertar(Nodo *raiz, int valor) {
    if (raiz == NULL) {
        return crear(valor);
    }
    if (valor < raiz->valor) {
        raiz->izq = insertar(raiz->izq, valor);
    } else {
        raiz->der = insertar(raiz->der, valor);
    }
    return raiz;
}

void en_orden(Nodo *nodo) {
    if (nodo != NULL) {
        en_orden(nodo->izq);
        printf("%d ", nodo->valor);
        en_orden(nodo->der);
    }
}

void liberar(Nodo *nodo) {
    if (nodo != NULL) {
        liberar(nodo->izq);
        liberar(nodo->der);
        free(nodo);
    }
}

int main(void) {
    int datos[] = {50, 30, 70, 20, 40, 60};
    Nodo *raiz = NULL;
    for (int i = 0; i < 6; i++) {
        raiz = insertar(raiz, datos[i]);
    }
    en_orden(raiz);
    printf("\n");
    liberar(raiz);
    return 0;
}
