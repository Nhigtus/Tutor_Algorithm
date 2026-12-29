// Arreglo dinámico: cuando se llena, pide el doble de memoria.
#include <stdio.h>
#include <stdlib.h>

typedef struct {
    int *datos;
    int usados;
    int capacidad;
} Arreglo;

void agregar(Arreglo *a, int valor) {
    if (a->usados == a->capacidad) {
        a->capacidad = a->capacidad == 0 ? 2 : a->capacidad * 2;
        a->datos = realloc(a->datos, a->capacidad * sizeof(int));
    }
    a->datos[a->usados] = valor;
    a->usados++;
}

int main(void) {
    Arreglo a = {NULL, 0, 0};
    for (int i = 1; i <= 6; i++) {
        agregar(&a, i * 10);
    }
    for (int i = 0; i < a.usados; i++) {
        printf("%d ", a.datos[i]);
    }
    printf("\nCapacidad: %d\n", a.capacidad);
    free(a.datos);
    return 0;
}
