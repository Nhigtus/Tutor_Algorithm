// Árbol AVL: después de cada inserción, una rotación lo mantiene equilibrado.
#include <stdio.h>
#include <stdlib.h>

typedef struct Nodo {
    int valor;
    int altura;
    struct Nodo *izq;
    struct Nodo *der;
} Nodo;

int altura(Nodo *nodo) {
    return nodo == NULL ? 0 : nodo->altura;
}

void medir(Nodo *nodo) {
    int a = altura(nodo->izq), b = altura(nodo->der);
    nodo->altura = 1 + (a > b ? a : b);
}

Nodo *rotar_derecha(Nodo *nodo) {
    Nodo *sube = nodo->izq;
    nodo->izq = sube->der;
    sube->der = nodo;
    medir(nodo);
    medir(sube);
    return sube;
}

Nodo *rotar_izquierda(Nodo *nodo) {
    Nodo *sube = nodo->der;
    nodo->der = sube->izq;
    sube->izq = nodo;
    medir(nodo);
    medir(sube);
    return sube;
}

Nodo *insertar(Nodo *nodo, int valor) {
    if (nodo == NULL) {
        Nodo *nuevo = malloc(sizeof(Nodo));
        nuevo->valor = valor;
        nuevo->altura = 1;
        nuevo->izq = NULL;
        nuevo->der = NULL;
        return nuevo;
    }
    if (valor < nodo->valor) {
        nodo->izq = insertar(nodo->izq, valor);
    } else {
        nodo->der = insertar(nodo->der, valor);
    }
    medir(nodo);
    int factor = altura(nodo->izq) - altura(nodo->der);
    if (factor > 1) { // pesa más a la izquierda
        if (valor > nodo->izq->valor) {
            nodo->izq = rotar_izquierda(nodo->izq);
        }
        return rotar_derecha(nodo);
    }
    if (factor < -1) { // pesa más a la derecha
        if (valor < nodo->der->valor) {
            nodo->der = rotar_derecha(nodo->der);
        }
        return rotar_izquierda(nodo);
    }
    return nodo;
}

Nodo *construir(int valores[], int n) {
    Nodo *raiz = NULL;
    for (int i = 0; i < n; i++) {
        raiz = insertar(raiz, valores[i]);
    }
    return raiz;
}

void liberar(Nodo *nodo) {
    if (nodo != NULL) {
        liberar(nodo->izq);
        liberar(nodo->der);
        free(nodo);
    }
}

int main(void) {
    int valores[] = {10, 20, 30, 40, 50, 25};
    Nodo *raiz = construir(valores, 6);
    printf("Raíz: %d con altura %d\n", raiz->valor, raiz->altura);
    liberar(raiz);
    return 0;
}
