#include <stdio.h>
#include <stdlib.h>
#include <stdbool.h>
#define TAM 7
typedef struct Pila { int *datos; int tope, cap; } Pila;
typedef struct Entrada { int clave; int valor; struct Entrada *sig; } Entrada;
typedef struct { int items[10]; int frente, fin; } Cola;
Entrada *tabla[TAM];
Pila *crear(int cap) { Pila *p = malloc(sizeof(Pila)); p->datos = malloc(cap * sizeof(int)); p->tope = -1; p->cap = cap; return p; }
bool vacia(Pila *p) { return p->tope == -1; }
void apilar(Pila *p, int x) {
    if (p->tope + 1 == p->cap) { p->cap *= 2; p->datos = realloc(p->datos, p->cap * sizeof(int)); }
    p->datos[++p->tope] = x;
}
int desapilar(Pila *p) { return p->datos[p->tope--]; }
void poner(int k, int v) {
    int h = k % TAM;
    for (Entrada *e = tabla[h]; e; e = e->sig) if (e->clave == k) { e->valor = v; return; }
    Entrada *e = malloc(sizeof *e);
    e->clave = k; e->valor = v; e->sig = tabla[h]; tabla[h] = e;
}
int buscar(int k) { for (Entrada *e = tabla[k % TAM]; e != NULL; e = e->sig) if (e->clave == k) return e->valor; return -1; }
void encolar(Cola *c, int x) { c->items[c->fin++] = x; }
int desencolar(Cola *c) { return c->items[c->frente++]; }
int main() {
    Pila *p = crear(2);
    for (int i = 1; i <= 5; i++) apilar(p, i * 10);
    while (!vacia(p)) printf("%d ", desapilar(p));
    printf("cap %d\n", p->cap);
    free(p->datos); free(p);
    poner(1, 100); poner(8, 800); poner(15, 1500); poner(8, 801);
    printf("%d %d %d %d\n", buscar(1), buscar(8), buscar(15), buscar(22));
    Cola c = {.frente = 0, .fin = 0};
    encolar(&c, 4); encolar(&c, 5);
    int primero = desencolar(&c);
    printf("%d %d\n", primero, c.fin - c.frente);
    for (int i = 0; i < TAM; i++) while (tabla[i]) { Entrada *s = tabla[i]->sig; free(tabla[i]); tabla[i] = s; }
    return 0;
}
