#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct Nodo {
    int dato;
    struct Nodo *sig;
} Nodo;

typedef struct { double x, y; } Punto;
struct Persona { char nombre[20]; int edad; Punto casa; };
typedef struct Arbol { int valor; struct Arbol *izq, *der; } Arbol;
union Dato { int i; unsigned char b[4]; };

Nodo *insertar(Nodo *cabeza, int dato) {
    Nodo *n = (Nodo *)malloc(sizeof(Nodo));
    n->dato = dato;
    n->sig = cabeza;
    return n;
}
Punto mover(Punto p, double dx) { p.x += dx; return p; }
Arbol *agregar(Arbol *a, int v) {
    if (a == NULL) {
        a = malloc(sizeof *a);
        *a = (Arbol){v, NULL, NULL};
    } else if (v < a->valor) a->izq = agregar(a->izq, v);
    else a->der = agregar(a->der, v);
    return a;
}
void recorrer(const Arbol *a) { if (a) { recorrer(a->izq); printf("%d ", a->valor); recorrer(a->der); } }
void liberar(Arbol *a) { if (!a) return; liberar(a->izq); liberar(a->der); free(a); }

int main(void) {
    Nodo *lista = NULL;
    for (int i = 0; i < 5; i++) lista = insertar(lista, i * i);
    for (Nodo *p = lista; p != NULL; p = p->sig) printf("%d -> ", p->dato);
    printf("NULL\n");
    while (lista) { Nodo *t = lista; lista = lista->sig; free(t); }
    Punto a = {1.5, 2.5}, b = mover(a, 10);
    printf("%.1f %.1f %.1f\n", a.x, b.x, mover(b, 1).x);
    struct Persona g[3] = {{"Ana", 20, {1, 2}}, {.nombre = "Luis", .edad = 31}, {"Eva"}};
    g[2] = g[0];
    g[2].edad++;
    strcpy(g[2].nombre, "Copia");
    for (int i = 0; i < 3; i++) printf("%s %d %.0f\n", g[i].nombre, g[i].edad, g[i].casa.y);
    printf("%lu %lu %lu\n", sizeof(Punto), sizeof(struct Persona), sizeof(Nodo));
    int datos[] = {50, 30, 70, 20, 40, 60, 80};
    Arbol *raiz = NULL;
    for (int i = 0; i < 7; i++) raiz = agregar(raiz, datos[i]);
    recorrer(raiz);
    printf("\n");
    liberar(raiz);
    union Dato d;
    d.i = 0x01020304;
    printf("%d %d\n", d.b[0], d.b[3]);
    struct Persona *pp = &g[1];
    (*pp).edad += 1;
    pp->casa.x = 3;
    printf("%d %.0f\n", g[1].edad, g[1].casa.x);
    return 0;
}
