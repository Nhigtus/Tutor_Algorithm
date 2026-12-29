// Invertir una lista enlazada cambiando sus punteros.
#include <stdio.h>
#include <stdlib.h>

typedef struct Nodo {
    int dato;
    struct Nodo *siguiente;
} Nodo;

Nodo *agregar(Nodo *cabeza, int dato) {
    Nodo *nuevo = malloc(sizeof(Nodo));
    nuevo->dato = dato;
    nuevo->siguiente = cabeza;
    return nuevo;
}

Nodo *invertir(Nodo *cabeza) {
    Nodo *previo = NULL;
    Nodo *actual = cabeza;
    while (actual != NULL) {
        Nodo *resto = actual->siguiente;
        actual->siguiente = previo;
        previo = actual;
        actual = resto;
    }
    return previo;
}

int main(void) {
    Nodo *lista = NULL;
    for (int i = 5; i >= 1; i--) {
        lista = agregar(lista, i);
    }
    lista = invertir(lista);
    while (lista != NULL) {
        Nodo *actual = lista;
        printf("%d ", actual->dato);
        lista = lista->siguiente;
        free(actual);
    }
    printf("\n");
    return 0;
}
